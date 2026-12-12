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

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use iceoryx2_integrations_ros2_interop::RosHeader;
use iceoryx2_link_adapter::{SampleBytesRef, SampleDestination, SampleLengths, TakeOutcome};
use iceoryx2_log::{fail, origin};
use zenoh::Wait;
use zenoh::liveliness::LivelinessToken;
use zenoh::sample::Sample;
use zenoh_ext::{AdvancedPublisher, AdvancedSubscriber};

use crate::codec::{Gid, MessageInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishSubscribeEndpointsError {
    Publish,
    Take,
}

impl core::fmt::Display for PublishSubscribeEndpointsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "PublishSubscribeEndpointsError::{self:?}")
    }
}

impl core::error::Error for PublishSubscribeEndpointsError {}

pub struct PublishSubscribeEndpoints {
    _publisher_token: LivelinessToken,
    _subscription_token: LivelinessToken,
    publisher: AdvancedPublisher<'static>,
    _subscriber: AdvancedSubscriber<()>,
    queue: Arc<Mutex<VecDeque<Sample>>>,
    gid: Gid,
    sequence_number: i64,
}

impl PublishSubscribeEndpoints {
    pub(crate) fn new(
        publisher: AdvancedPublisher<'static>,
        subscriber: AdvancedSubscriber<()>,
        queue: Arc<Mutex<VecDeque<Sample>>>,
        gid: Gid,
        publisher_token: LivelinessToken,
        subscription_token: LivelinessToken,
    ) -> Self {
        Self {
            _publisher_token: publisher_token,
            _subscription_token: subscription_token,
            publisher,
            _subscriber: subscriber,
            queue,
            gid,
            sequence_number: 0,
        }
    }
}

impl iceoryx2_link_adapter::PublishSubscribeEndpoints for PublishSubscribeEndpoints {
    type Failure = PublishSubscribeEndpointsError;

    /// Publishes the payload bytes of the provided sample. A [`RosHeader`]
    /// header becomes the attachment, otherwise the publisher's own
    /// sequence number, the current time and its gid do.
    fn publish(&mut self, sample: SampleBytesRef<'_>) -> Result<(), Self::Failure> {
        let origin = origin!("PublishSubscribeEndpoints::publish");

        let header = sample.header.split_first_chunk().and_then(|(gid, rest)| {
            let (source_timestamp_ns, rest) = rest.split_first_chunk()?;
            let (sequence_number, []) = rest.split_first_chunk()? else {
                return None;
            };
            Some(RosHeader {
                gid: *gid,
                source_timestamp_ns: i64::from_ne_bytes(*source_timestamp_ns),
                sequence_number: u64::from_ne_bytes(*sequence_number),
            })
        });
        let message_info = match header {
            Some(header) => MessageInfo::from(&header),
            None => {
                self.sequence_number += 1;
                MessageInfo {
                    sequence_number: self.sequence_number,
                    source_timestamp: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as i64,
                    gid: self.gid,
                }
            }
        };

        fail!(
            from origin,
            when self
                .publisher
                .put(sample.payload)
                .attachment(message_info.encode())
                .wait(),
            with PublishSubscribeEndpointsError::Publish,
            "Failed to publish a message"
        );

        Ok(())
    }

    /// Writes the received bytes into the provided destination.
    ///
    /// The payload location is populated with the received bytes in wire form.
    /// The header location is populated with the attachment as a
    /// [`RosHeader`].
    fn take<'a>(
        &mut self,
        destination: impl SampleDestination<'a>,
    ) -> Result<TakeOutcome<()>, Self::Failure> {
        let origin = origin!("PublishSubscribeEndpoints::take");

        let received = fail!(
            from origin,
            when self.queue.lock(),
            with PublishSubscribeEndpointsError::Take,
            "Failed to lock the poisoned queue of received messages"
        )
        .pop_front();
        let Some(received) = received else {
            return Ok(TakeOutcome::Empty);
        };

        let Some(Ok(message_info)) = received
            .attachment()
            .map(|attachment| MessageInfo::decode(&attachment.to_bytes()))
        else {
            return Ok(TakeOutcome::Skipped);
        };
        if message_info.gid == self.gid {
            return Ok(TakeOutcome::Skipped);
        }

        let payload = received.payload().to_bytes();
        let lengths = SampleLengths {
            header: size_of::<RosHeader>(),
            payload: payload.len(),
        };
        let Some(locations) = destination.for_lengths(lengths) else {
            return Ok(TakeOutcome::Declined);
        };
        let header = RosHeader::from(&message_info);
        let (gid, rest) = locations.header.split_at_mut(size_of_val(&header.gid));
        let (source_timestamp_ns, sequence_number) =
            rest.split_at_mut(size_of_val(&header.source_timestamp_ns));
        gid.copy_from_slice(&header.gid);
        source_timestamp_ns.copy_from_slice(&header.source_timestamp_ns.to_ne_bytes());
        sequence_number.copy_from_slice(&header.sequence_number.to_ne_bytes());
        locations.payload.copy_from_slice(&payload);

        Ok(TakeOutcome::Taken(()))
    }
}
