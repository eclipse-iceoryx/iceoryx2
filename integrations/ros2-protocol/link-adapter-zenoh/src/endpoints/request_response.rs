// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache Software License 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
// which is available at https://opensource.org/licenses/MIT.
//
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use iceoryx2_link_adapter::{
    ClientRequestId, RequestDestination, ResponseDestination, ResponseKind, SampleBytesRef,
    TakeOutcome,
};
use iceoryx2_link_backend::WakeHandle;
use iceoryx2_log::{fail, origin, warn};
use zenoh::Wait;
use zenoh::handlers::CallbackDrop;
use zenoh::liveliness::LivelinessToken;
use zenoh::query::{Querier, Query, Queryable, Reply};

use super::{source_timestamp, write_message};
use crate::adapter::signal;
use crate::codec::{Gid, MessageInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestResponseEndpointsError {
    Send,
    Take,
}

impl core::fmt::Display for RequestResponseEndpointsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "RequestResponseEndpointsError::{self:?}")
    }
}

impl core::error::Error for RequestResponseEndpointsError {}

type Replies = VecDeque<(i64, Option<Reply>)>;

/// The gateway's client and server on a ROS 2 service.
///
/// A ROS 2 server sends exactly one response per request. A taken
/// response is followed by the end of its stream, and only the first
/// response to a taken request is sent.
pub struct RequestResponseEndpoints {
    _tokens: [LivelinessToken; 2],
    queryable: Queryable<()>,
    querier: Querier<'static>,
    queries: Arc<Mutex<VecDeque<Query>>>,
    replies: Arc<Mutex<Replies>>,
    wake: Arc<Mutex<Option<WakeHandle>>>,
    gid: Gid,
    sequence_number: i64,
    sent: BTreeMap<i64, ClientRequestId>,
    pending_ends: VecDeque<ClientRequestId>,
    taken: HashMap<(Gid, i64), Query>,
}

impl RequestResponseEndpoints {
    pub(crate) fn new(
        tokens: [LivelinessToken; 2],
        queryable: Queryable<()>,
        querier: Querier<'static>,
        queries: Arc<Mutex<VecDeque<Query>>>,
        wake: Arc<Mutex<Option<WakeHandle>>>,
        gid: Gid,
    ) -> Self {
        Self {
            _tokens: tokens,
            queryable,
            querier,
            queries,
            replies: Arc::new(Mutex::new(VecDeque::new())),
            wake,
            gid,
            sequence_number: 0,
            sent: BTreeMap::new(),
            pending_ends: VecDeque::new(),
            taken: HashMap::new(),
        }
    }
}

impl iceoryx2_link_adapter::RequestResponseEndpoints for RequestResponseEndpoints {
    type Failure = RequestResponseEndpointsError;
    type ServerRequestId = (Gid, i64);

    /// Sends the payload bytes of the request.
    ///
    /// The header is ignored, the attachment carries the client's own
    /// sequence number and gid.
    fn send_request(
        &mut self,
        id: ClientRequestId,
        request: SampleBytesRef<'_>,
    ) -> Result<(), Self::Failure> {
        let origin = origin!("RequestResponseEndpoints::send_request");

        self.sequence_number += 1;
        let sequence_number = self.sequence_number;
        let message_info = MessageInfo {
            sequence_number,
            source_timestamp: source_timestamp(),
            gid: self.gid,
        };
        let replies = Arc::clone(&self.replies);
        let ended = Arc::clone(&self.replies);
        let wake = Arc::clone(&self.wake);
        let woken = Arc::clone(&self.wake);
        fail!(
            from origin,
            when self
                .querier
                .get()
                .payload(request.payload)
                .attachment(message_info.encode())
                .with(CallbackDrop {
                    callback: move |reply| {
                        if let Ok(mut replies) = replies.lock() {
                            replies.push_back((sequence_number, Some(reply)));
                        }
                        signal(&wake);
                    },
                    drop: move || {
                        if let Ok(mut ended) = ended.lock() {
                            ended.push_back((sequence_number, None));
                        }
                        signal(&woken);
                    },
                })
                .wait(),
            with RequestResponseEndpointsError::Send,
            "Failed to send the request {}", id
        );
        self.sent.insert(sequence_number, id);

        Ok(())
    }

    /// Writes the received response into the destination of its request.
    ///
    /// The payload location is populated with the received bytes in wire form.
    /// The header location is populated with the attachment as a
    /// [`RosHeader`](iceoryx2_integrations_ros2_interop::RosHeader). The end
    /// of the stream follows the response on the next take. A query that ends
    /// without a response ends the stream of its request.
    fn take_response<'a>(
        &mut self,
        destination: impl ResponseDestination<'a>,
    ) -> Result<TakeOutcome<(ClientRequestId, ResponseKind)>, Self::Failure> {
        let origin = origin!("RequestResponseEndpoints::take_response");

        if let Some(id) = self.pending_ends.pop_front() {
            return Ok(TakeOutcome::Taken((id, ResponseKind::End)));
        }

        let received = fail!(
            from origin,
            when self.replies.lock(),
            with RequestResponseEndpointsError::Take,
            "Failed to lock the poisoned queue of received replies"
        )
        .pop_front();
        let Some((sequence_number, reply)) = received else {
            return Ok(TakeOutcome::Empty);
        };
        let Some(reply) = reply else {
            return Ok(match self.sent.remove(&sequence_number) {
                Some(id) => TakeOutcome::Taken((id, ResponseKind::End)),
                None => TakeOutcome::Skipped,
            });
        };

        let Ok(sample) = reply.result() else {
            return Ok(TakeOutcome::Skipped);
        };
        let Some(Ok(message_info)) = sample
            .attachment()
            .map(|attachment| MessageInfo::decode(&attachment.to_bytes()))
        else {
            return Ok(TakeOutcome::Skipped);
        };
        if message_info.sequence_number != sequence_number || message_info.gid != self.gid {
            return Ok(TakeOutcome::Skipped);
        }
        let Some(id) = self.sent.remove(&sequence_number) else {
            return Ok(TakeOutcome::Skipped);
        };
        let Some(destination) = destination.of(id) else {
            return Ok(TakeOutcome::Skipped);
        };

        self.pending_ends.push_back(id);

        if !write_message(destination, &message_info, &sample.payload().to_bytes()) {
            return Ok(TakeOutcome::Declined);
        }

        Ok(TakeOutcome::Taken((id, ResponseKind::Response)))
    }

    /// Writes the received request into the destination.
    ///
    /// The payload location is populated with the received bytes in wire form.
    /// The header location is populated with the attachment as a
    /// [`RosHeader`](iceoryx2_integrations_ros2_interop::RosHeader).
    fn take_request<'a>(
        &mut self,
        destination: impl RequestDestination<'a>,
    ) -> Result<TakeOutcome<(Gid, i64)>, Self::Failure> {
        let origin = origin!("RequestResponseEndpoints::take_request");

        let received = fail!(
            from origin,
            when self.queries.lock(),
            with RequestResponseEndpointsError::Take,
            "Failed to lock the poisoned queue of received requests"
        )
        .pop_front();
        let Some(query) = received else {
            return Ok(TakeOutcome::Empty);
        };

        let (Some(Ok(message_info)), Some(payload)) = (
            query
                .attachment()
                .map(|attachment| MessageInfo::decode(&attachment.to_bytes())),
            query.payload(),
        ) else {
            return Ok(TakeOutcome::Skipped);
        };
        let id = (message_info.gid, message_info.sequence_number);
        if self.taken.contains_key(&id) {
            return Ok(TakeOutcome::Skipped);
        }

        if !write_message(destination, &message_info, &payload.to_bytes()) {
            return Ok(TakeOutcome::Declined);
        }
        self.taken.insert(id, query);

        Ok(TakeOutcome::Taken(id))
    }

    /// Sends the payload bytes of the response to the client of the request.
    ///
    /// The header is ignored. A second response to the same request is
    /// dropped.
    fn send_response(
        &mut self,
        id: &(Gid, i64),
        response: SampleBytesRef<'_>,
    ) -> Result<(), Self::Failure> {
        let origin = origin!("RequestResponseEndpoints::send_response");

        let Some(query) = self.taken.remove(id) else {
            warn!(
                from origin,
                "A further response to the request {} is dropped, a ROS 2 service answers once",
                id.1
            );
            return Ok(());
        };
        let (gid, sequence_number) = *id;
        let message_info = MessageInfo {
            sequence_number,
            source_timestamp: source_timestamp(),
            gid,
        };
        fail!(
            from origin,
            when query
                .reply(self.queryable.key_expr().clone(), response.payload)
                .attachment(message_info.encode())
                .wait(),
            with RequestResponseEndpointsError::Send,
            "Failed to send the response to the request {}", sequence_number
        );

        Ok(())
    }

    /// Ends the query of the request, if no response ended it yet.
    fn end_response_stream(&mut self, id: (Gid, i64)) -> Result<(), Self::Failure> {
        self.taken.remove(&id);
        Ok(())
    }
}
