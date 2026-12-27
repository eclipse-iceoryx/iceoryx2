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

use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use iceoryx2::service::messaging_pattern::MessagingPattern;
use iceoryx2_bb_concurrency::cell::{Cell, RefCell};
use iceoryx2_bb_elementary::generation::Generation;
use iceoryx2_bb_testing::{assert_that, instantiate_conformance_tests};
use iceoryx2_bb_testing_macros::test;
use iceoryx2_integrations_ros2_interop::RosHeader;
use iceoryx2_integrations_ros2_protocol_link_adapter_zenoh::codec::{
    Durability, EntityKind, Gid, History, MessageInfo, NodeInfo, Reliability, Token, TopicInfo,
    topic_key,
};
use iceoryx2_integrations_ros2_protocol_link_adapter_zenoh::{
    Config, EndpointDescription, EndpointSettings, ListError, MessageType, OpenError,
    RmwZenohAdapter, endpoints,
};
use iceoryx2_link_adapter::{
    Adapter, ClientRequestId, EndpointTypes, PublishSubscribeEndpoints, RequestResponseEndpoints,
    ResponseKind, SampleBytes, SampleBytesRef, SampleBytesRefMut, SampleDestination, SampleLengths,
    TakeOutcome, UnsupportedEndpoints,
};
use iceoryx2_link_backend::{Reactive, WakeHandle};
use iceoryx2_link_conformance_tests::fixture::{
    AdapterFixture, Describable, PropagatesMessages, PropagatesRequestResponseMessages,
    ResponseMessage,
};
use iceoryx2_link_conformance_tests::testing::{ClientRequestIds, WakeSource, retry};
use zenoh::Wait;
use zenoh::handlers::FifoChannelHandler;
use zenoh::liveliness::LivelinessToken;
use zenoh::pubsub::{Publisher, Subscriber};
use zenoh::query::{ConsolidationMode, Querier, Query, QueryTarget, Queryable, Reply};
use zenoh::sample::{Locality, Sample};
use zenoh_ext::{AdvancedPublisherBuilderExt, CacheConfig, MissDetectionConfig};

use crate::discovery_tests::{
    ADD_TWO_INTS, ADD_TWO_INTS_HASH, ADD_TWO_INTS_TYPE, CHATTER, Emulator, STRING_HASH,
    STRING_TYPE, TIMEOUT, adapter, add_two_ints, domain_id, string_topic, zenoh_config,
};

const NODE_ID: &str = "0";
const PUBLISHER_ID: &str = "10";
const SUBSCRIPTION_ID: &str = "11";
const SERVER_ID: &str = "10";
const CLIENT_ID: &str = "11";
const ROOT: &str = "/";
const NODE_NAME: &str = "talker";
const CDR_LE: [u8; 4] = [0x00, 0x01, 0x00, 0x00];
const SOURCE_TIMESTAMP: i64 = 0x18ea_b628_1944_cf1f;
const VALUE: u64 = 7;
const OTHER_VALUE: u64 = 8;
const NO_HEADER: &[u8] = &[];
const HEADER: RosHeader = RosHeader {
    gid: [0x2a; 16],
    source_timestamp_ns: SOURCE_TIMESTAMP,
    sequence_number: 18,
};
const TIMESTAMPING_KEY: &str = "timestamping/enabled";
const CONNECT_KEY: &str = "connect/endpoints";
const ROUTER_CONFIG: [(&str, &str); 3] = [
    ("mode", r#""router""#),
    ("listen/endpoints", r#"["tcp/127.0.0.1:0"]"#),
    ("scouting/multicast/enabled", "false"),
];
const ENABLED: &str = "true";
const PAYLOAD: &[u8] = b"payload";
const MALFORMED: [u8; 3] = [1, 2, 3];
const OVERFLOW: usize = 3;
const GATEWAY_TOKENS: usize = 5;
const ADVANCED_PUBLISHERS: &str = "@adv/pub/**";
const ADVANCED_SUBSCRIBERS: &str = "@adv/sub/**";
const BARRIER: &str = "/barrier";
const TOKENS: u64 = 2;
const ENDPOINTS_PER_KIND: usize = 2;

pub struct SharedAdapter(Rc<RefCell<RmwZenohAdapter>>);

impl Adapter for SharedAdapter {
    type ListError = ListError;
    type OpenError = OpenError;
    type EndpointSettings = EndpointSettings;
    type EndpointTypes = EndpointTypes<MessageType>;
    type PublishSubscribeEndpoints = endpoints::PublishSubscribeEndpoints;
    type RequestResponseEndpoints = endpoints::RequestResponseEndpoints;
    type EventEndpoints = UnsupportedEndpoints;

    fn generation(&self) -> Generation {
        self.0.borrow().generation()
    }

    fn endpoints(&self, callback: &mut dyn FnMut(&EndpointDescription)) -> Result<(), ListError> {
        self.0.borrow().endpoints(callback)
    }

    fn publish_subscribe(
        &mut self,
        description: &EndpointDescription,
    ) -> Result<endpoints::PublishSubscribeEndpoints, OpenError> {
        self.0.borrow_mut().publish_subscribe(description)
    }

    fn request_response(
        &mut self,
        description: &EndpointDescription,
    ) -> Result<endpoints::RequestResponseEndpoints, OpenError> {
        self.0.borrow_mut().request_response(description)
    }

    fn event(
        &mut self,
        description: &EndpointDescription,
    ) -> Result<UnsupportedEndpoints, OpenError> {
        self.0.borrow_mut().event(description)
    }
}

impl Reactive for SharedAdapter {
    fn attach(&mut self, wake: WakeHandle) {
        self.0.borrow_mut().attach(wake);
    }
}

pub struct RmwZenohFixture {
    domain_id: usize,
    adapter: Option<Rc<RefCell<RmwZenohAdapter>>>,
}

impl AdapterFixture for RmwZenohFixture {
    type SampleTypes = MessageType;
    type Adapter = SharedAdapter;
    type RemoteEndpoints = RemoteEndpoints;

    fn new() -> Self {
        Self {
            domain_id: domain_id(),
            adapter: None,
        }
    }

    fn adapter(&mut self) -> SharedAdapter {
        let adapter = Rc::new(RefCell::new(adapter(self.domain_id, rmw_zenoh_config())));
        self.adapter = Some(Rc::clone(&adapter));
        SharedAdapter(adapter)
    }

    fn remote_endpoints(&mut self, pattern: MessagingPattern) -> RemoteEndpoints {
        assert_that!(pattern, eq MessagingPattern::PublishSubscribe);
        let adapter = self.adapter.clone().expect("the adapter is created first");
        RemoteEndpoints::new(self.domain_id, adapter)
    }
}

pub struct RemoteEndpoints {
    adapter: Rc<RefCell<RmwZenohAdapter>>,
    description: EndpointDescription,
    gid: Gid,
    sequence_number: Cell<i64>,
    tokens: Vec<LivelinessToken>,
    publisher: Publisher<'static>,
    subscriber: Subscriber<FifoChannelHandler<Sample>>,
    emulator: Emulator,
}

impl RemoteEndpoints {
    fn new(domain_id: usize, adapter: Rc<RefCell<RmwZenohAdapter>>) -> Self {
        let emulator = Emulator::new(domain_id);

        let description = string_topic(CHATTER);
        let topic = TopicInfo {
            name: CHATTER.to_string(),
            type_name: STRING_TYPE.to_string(),
            type_hash: STRING_HASH.to_string(),
            qos: description.settings.qos,
        };
        let publisher_token = Token {
            zid: emulator.session.zid().to_string(),
            node_id: NODE_ID.to_string(),
            entity_id: PUBLISHER_ID.to_string(),
            kind: EntityKind::Publisher,
            node: NodeInfo {
                domain_id,
                enclave: ROOT.to_string(),
                namespace: ROOT.to_string(),
                name: NODE_NAME.to_string(),
            },
            topic: Some(topic.clone()),
        };
        let subscription_token = Token {
            entity_id: SUBSCRIPTION_ID.to_string(),
            kind: EntityKind::Subscription,
            ..publisher_token.clone()
        };

        let key = topic_key(domain_id, &topic);
        let since = generation(&adapter);
        let publisher = emulator
            .session
            .declare_publisher(key.clone())
            .allowed_destination(Locality::Remote)
            .wait()
            .expect("the publisher is declared");
        let subscriber = emulator
            .session
            .declare_subscriber(key)
            .allowed_origin(Locality::Remote)
            .wait()
            .expect("the subscriber is declared");
        let tokens = [&publisher_token, &subscription_token]
            .into_iter()
            .map(|token| {
                emulator
                    .session
                    .liveliness()
                    .declare_token(token.key())
                    .wait()
                    .expect("the token is declared")
            })
            .collect();

        let remote = Self {
            adapter,
            description,
            gid: Gid::from_token_key(&publisher_token.key()),
            sequence_number: Cell::new(0),
            tokens,
            publisher,
            subscriber,
            emulator,
        };
        heard(&remote.adapter, since);
        remote
    }

    fn received(&self) -> Option<(MessageInfo, Vec<u8>)> {
        loop {
            let sample = self
                .subscriber
                .try_recv()
                .expect("the subscriber is open")?;
            if let Some(attachment) = sample.attachment()
                && let Ok(message_info) = MessageInfo::decode(&attachment.to_bytes())
            {
                return Some((message_info, sample.payload().to_bytes().to_vec()));
            }
        }
    }
}

impl Drop for RemoteEndpoints {
    fn drop(&mut self) {
        let since = generation(&self.adapter);
        self.tokens.clear();
        heard(&self.adapter, since);
    }
}

impl Describable for RemoteEndpoints {
    type Settings = EndpointSettings;
    type Types = EndpointTypes<MessageType>;

    fn description(&self) -> &EndpointDescription {
        &self.description
    }

    fn sync(&self, timeout: Duration) -> bool {
        retry(
            || match self
                .publisher
                .matching_status()
                .wait()
                .expect("the matching status is read")
                .matching()
            {
                true => Ok(()),
                false => Err("the publisher is not matched"),
            },
            timeout,
        )
        .is_ok()
    }
}

impl PropagatesMessages for RemoteEndpoints {
    type Value = String;

    fn value(&self, n: u64) -> String {
        format!("value {n}")
    }

    fn encode(&self, value: &String) -> Vec<u8> {
        let length = u32::try_from(value.len() + 1).expect("the string fits a CDR string");
        [&CDR_LE[..], &length.to_le_bytes(), value.as_bytes(), &[0]].concat()
    }

    fn decode(&self, bytes: &[u8]) -> String {
        let (length, string) = bytes[CDR_LE.len()..]
            .split_first_chunk()
            .expect("the CDR holds a string length");
        let length = u32::from_le_bytes(*length) as usize;
        String::from_utf8(string[..length - 1].to_vec()).expect("the CDR holds a UTF-8 string")
    }

    fn send(&self, value: String) {
        self.sequence_number.set(self.sequence_number.get() + 1);
        let message_info = MessageInfo {
            sequence_number: self.sequence_number.get(),
            source_timestamp: SOURCE_TIMESTAMP,
            gid: self.gid,
        };
        self.publisher
            .put(self.encode(&value))
            .attachment(message_info.encode())
            .wait()
            .expect("the message is published");
    }

    fn receive(&self) -> Option<String> {
        self.received().map(|(_, payload)| self.decode(&payload))
    }
}

instantiate_conformance_tests!(
    iceoryx2_link_conformance_tests::adapter_discovery,
    RmwZenohFixture
);
instantiate_conformance_tests!(
    iceoryx2_link_conformance_tests::adapter_publish_subscribe,
    RmwZenohFixture
);
instantiate_conformance_tests!(
    iceoryx2_link_conformance_tests::adapter_wake,
    RmwZenohFixture
);

pub struct RmwZenohServiceFixture(RmwZenohFixture);

impl AdapterFixture for RmwZenohServiceFixture {
    type SampleTypes = MessageType;
    type Adapter = SharedAdapter;
    type RemoteEndpoints = RemoteServiceEndpoints;

    fn new() -> Self {
        Self(RmwZenohFixture::new())
    }

    fn adapter(&mut self) -> SharedAdapter {
        self.0.adapter()
    }

    fn remote_endpoints(&mut self, pattern: MessagingPattern) -> RemoteServiceEndpoints {
        assert_that!(pattern, eq MessagingPattern::RequestResponse);
        let adapter = self
            .0
            .adapter
            .clone()
            .expect("the adapter is created first");
        RemoteServiceEndpoints::new(self.0.domain_id, adapter)
    }
}

pub struct RemoteServiceEndpoints {
    adapter: Rc<RefCell<RmwZenohAdapter>>,
    description: EndpointDescription,
    gid: Gid,
    sequence_number: Cell<i64>,
    tokens: Vec<LivelinessToken>,
    querier: Querier<'static>,
    queryable: Queryable<FifoChannelHandler<Query>>,
    taken: RefCell<BTreeMap<i64, (MessageInfo, Query)>>,
    replies: RefCell<VecDeque<(i64, FifoChannelHandler<Reply>)>>,
    emulator: Emulator,
}

impl RemoteServiceEndpoints {
    fn new(domain_id: usize, adapter: Rc<RefCell<RmwZenohAdapter>>) -> Self {
        let emulator = Emulator::new(domain_id);

        let description = add_two_ints();
        let service = TopicInfo {
            name: ADD_TWO_INTS.to_string(),
            type_name: ADD_TWO_INTS_TYPE.to_string(),
            type_hash: ADD_TWO_INTS_HASH.to_string(),
            qos: description.settings.qos,
        };
        let server_token = Token {
            zid: emulator.session.zid().to_string(),
            node_id: NODE_ID.to_string(),
            entity_id: SERVER_ID.to_string(),
            kind: EntityKind::ServiceServer,
            node: NodeInfo {
                domain_id,
                enclave: ROOT.to_string(),
                namespace: ROOT.to_string(),
                name: NODE_NAME.to_string(),
            },
            topic: Some(service.clone()),
        };
        let client_token = Token {
            entity_id: CLIENT_ID.to_string(),
            kind: EntityKind::ServiceClient,
            ..server_token.clone()
        };

        let key = topic_key(domain_id, &service);
        let since = generation(&adapter);
        let queryable = emulator
            .session
            .declare_queryable(key.clone())
            .complete(true)
            .wait()
            .expect("the queryable is declared");
        let querier = emulator
            .session
            .declare_querier(key)
            .target(QueryTarget::AllComplete)
            .consolidation(ConsolidationMode::None)
            .allowed_destination(Locality::Remote)
            .wait()
            .expect("the querier is declared");
        let tokens = [&server_token, &client_token]
            .into_iter()
            .map(|token| {
                emulator
                    .session
                    .liveliness()
                    .declare_token(token.key())
                    .wait()
                    .expect("the token is declared")
            })
            .collect();

        let remote = Self {
            adapter,
            description,
            gid: Gid::from_token_key(&client_token.key()),
            sequence_number: Cell::new(0),
            tokens,
            querier,
            queryable,
            taken: RefCell::new(BTreeMap::new()),
            replies: RefCell::new(VecDeque::new()),
            emulator,
        };
        heard(&remote.adapter, since);
        remote
    }
}

impl Drop for RemoteServiceEndpoints {
    fn drop(&mut self) {
        let since = generation(&self.adapter);
        self.tokens.clear();
        heard(&self.adapter, since);
    }
}

impl Describable for RemoteServiceEndpoints {
    type Settings = EndpointSettings;
    type Types = EndpointTypes<MessageType>;

    fn description(&self) -> &EndpointDescription {
        &self.description
    }

    fn sync(&self, timeout: Duration) -> bool {
        retry(
            || match self
                .querier
                .matching_status()
                .wait()
                .expect("the matching status is read")
                .matching()
            {
                true => Ok(()),
                false => Err("the querier is not matched"),
            },
            timeout,
        )
        .is_ok()
    }
}

impl PropagatesRequestResponseMessages for RemoteServiceEndpoints {
    type Request = (i64, i64);
    type Response = i64;
    type RequestId = i64;

    fn request(&self, n: u64) -> (i64, i64) {
        (n as i64, n as i64)
    }

    fn response(&self, n: u64) -> i64 {
        n as i64
    }

    fn encode_request(&self, (a, b): &(i64, i64)) -> Vec<u8> {
        [&CDR_LE[..], &a.to_le_bytes(), &b.to_le_bytes()].concat()
    }

    fn decode_request(&self, bytes: &[u8]) -> (i64, i64) {
        let (a, rest) = bytes[CDR_LE.len()..]
            .split_first_chunk()
            .expect("the CDR holds the first summand");
        let b = rest
            .first_chunk()
            .expect("the CDR holds the second summand");
        (i64::from_le_bytes(*a), i64::from_le_bytes(*b))
    }

    fn encode_response(&self, sum: &i64) -> Vec<u8> {
        [&CDR_LE[..], &sum.to_le_bytes()].concat()
    }

    fn decode_response(&self, bytes: &[u8]) -> i64 {
        i64::from_le_bytes(
            *bytes[CDR_LE.len()..]
                .first_chunk()
                .expect("the CDR holds the sum"),
        )
    }

    fn send_request(&self, request: (i64, i64)) -> i64 {
        self.sequence_number.set(self.sequence_number.get() + 1);
        let sequence_number = self.sequence_number.get();
        let message_info = MessageInfo {
            sequence_number,
            source_timestamp: SOURCE_TIMESTAMP,
            gid: self.gid,
        };
        let replies = self
            .querier
            .get()
            .payload(self.encode_request(&request))
            .attachment(message_info.encode())
            .wait()
            .expect("the request is sent");
        self.replies
            .borrow_mut()
            .push_back((sequence_number, replies));
        sequence_number
    }

    fn receive_request(&self) -> Option<(i64, (i64, i64))> {
        let query = self.queryable.try_recv().expect("the queryable is open")?;
        let message_info = MessageInfo::decode(
            &query
                .attachment()
                .expect("the request has an attachment")
                .to_bytes(),
        )
        .expect("the attachment decodes");
        let request = self.decode_request(
            &query
                .payload()
                .expect("the request has a payload")
                .to_bytes(),
        );
        self.taken
            .borrow_mut()
            .insert(message_info.sequence_number, (message_info, query));
        Some((message_info.sequence_number, request))
    }

    fn send_response(&self, id: i64, response: i64) {
        let taken = self.taken.borrow();
        let (message_info, query) = taken.get(&id).expect("the request was taken");
        query
            .reply(query.key_expr().clone(), self.encode_response(&response))
            .attachment(
                MessageInfo {
                    source_timestamp: SOURCE_TIMESTAMP,
                    ..*message_info
                }
                .encode(),
            )
            .wait()
            .expect("the response is sent");
    }

    fn end_response_stream(&self, id: i64) {
        self.taken.borrow_mut().remove(&id);
    }

    fn receive_response(&self) -> Option<(i64, ResponseMessage<i64>)> {
        let mut replies = self.replies.borrow_mut();
        let (sequence_number, pending) = replies.front()?;
        match pending.try_recv() {
            Ok(Some(reply)) => {
                let sample = reply.result().expect("the reply is a response");
                let message_info = MessageInfo::decode(
                    &sample
                        .attachment()
                        .expect("the response has an attachment")
                        .to_bytes(),
                )
                .expect("the attachment decodes");
                let response = self.decode_response(&sample.payload().to_bytes());
                Some((
                    message_info.sequence_number,
                    ResponseMessage::Response(response),
                ))
            }
            Ok(None) => None,
            Err(_) => {
                let sequence_number = *sequence_number;
                replies.pop_front();
                Some((sequence_number, ResponseMessage::End))
            }
        }
    }
}

instantiate_conformance_tests!(
    iceoryx2_link_conformance_tests::adapter_request_response,
    RmwZenohServiceFixture
);

fn take<E: PublishSubscribeEndpoints>(endpoints: &mut E) -> Option<SampleBytes> {
    let mut bytes = SampleBytes::default();
    match endpoints.take(&mut bytes).expect("taking succeeds") {
        TakeOutcome::Taken(()) => Some(bytes),
        TakeOutcome::Declined | TakeOutcome::Skipped | TakeOutcome::Empty => None,
    }
}

fn next<E: PublishSubscribeEndpoints>(endpoints: &mut E) -> TakeOutcome<()> {
    retry(
        || match endpoints
            .take(&mut SampleBytes::default())
            .expect("taking succeeds")
        {
            TakeOutcome::Empty => Err("no message arrived"),
            outcome => Ok(outcome),
        },
        TIMEOUT,
    )
    .expect("a message arrives")
}

fn published<E: PublishSubscribeEndpoints>(
    endpoints: &mut E,
    remote: &RemoteEndpoints,
    header: &[u8],
) -> Sample {
    retry(
        || {
            endpoints
                .publish(SampleBytesRef {
                    header,
                    payload: PAYLOAD,
                })
                .expect("publishing succeeds");
            remote
                .subscriber
                .try_recv()
                .expect("the subscriber is open")
                .ok_or("no message arrived")
        },
        TIMEOUT,
    )
    .expect("the message reaches the remote endpoints")
}

fn rmw_zenoh_config() -> zenoh::Config {
    let mut config = zenoh_config();
    config
        .insert_json5(TIMESTAMPING_KEY, ENABLED)
        .expect("timestamping is enabled");
    config
}

fn bytes_of(header: &RosHeader) -> Vec<u8> {
    [
        &header.gid[..],
        &header.source_timestamp_ns.to_ne_bytes(),
        &header.sequence_number.to_ne_bytes(),
    ]
    .concat()
}

fn generation(adapter: &RefCell<RmwZenohAdapter>) -> u64 {
    match adapter.borrow().generation() {
        Generation::At(generation) => generation,
        Generation::Untracked => panic!("the adapter tracks its generation"),
    }
}

fn heard(adapter: &RefCell<RmwZenohAdapter>, since: u64) {
    retry(
        || match generation(adapter) == since + TOKENS {
            true => Ok(()),
            false => Err("the adapter has not heard every token"),
        },
        TIMEOUT,
    )
    .expect("the adapter hears every token");
}

#[test]
fn ros_header_and_attachment_carry_the_same_fields() {
    let mut fixture = RmwZenohFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::PublishSubscribe);
    let mut own = adapter
        .publish_subscribe(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let sample = published(&mut own, &remote, &bytes_of(&HEADER));
    let attachment = sample.attachment().expect("the message has an attachment");
    assert_that!(MessageInfo::decode(&attachment.to_bytes()), eq Ok(MessageInfo::from(&HEADER)));

    remote.send(remote.value(VALUE));
    let taken = retry(|| take(&mut own).ok_or("no message arrived"), TIMEOUT)
        .expect("the message reaches the adapter");
    let sent = MessageInfo {
        sequence_number: 1,
        source_timestamp: SOURCE_TIMESTAMP,
        gid: remote.gid,
    };
    assert_that!(taken.header, eq bytes_of(&RosHeader::from(&sent)));
}

#[test]
fn the_adapter_is_connected_to_the_router_it_connects_to() {
    let config = Config {
        domain_id: domain_id(),
        ..Config::default()
    };
    let mut router_config = zenoh::Config::default();
    for (key, value) in ROUTER_CONFIG {
        router_config
            .insert_json5(key, value)
            .expect("the router config is set");
    }
    let router = zenoh::open(router_config).wait().expect("the router opens");
    let locators = router.info().locators().wait();
    let mut peer_config = rmw_zenoh_config();
    peer_config
        .insert_json5(
            CONNECT_KEY,
            &format!(r#"["{}"]"#, locators.first().expect("the router listens")),
        )
        .expect("the router endpoint is set");

    let without_router =
        RmwZenohAdapter::create(rmw_zenoh_config(), &config).expect("the adapter is created");
    let with_router =
        RmwZenohAdapter::create(peer_config, &config).expect("the adapter is created");

    assert_that!(without_router.is_connected_to_router(), eq false);
    assert_that!(with_router.is_connected_to_router(), eq true);
}

#[test]
fn late_subscription_receives_the_last_depth_messages_of_the_history() {
    let config = Config {
        domain_id: domain_id(),
        ..Config::default()
    };
    let mut description = string_topic(CHATTER);
    description.settings.qos.durability = Durability::TransientLocal;
    let mut cached = description.clone();
    cached.settings.qos.depth += OVERFLOW;

    let mut early =
        RmwZenohAdapter::create(rmw_zenoh_config(), &config).expect("the early adapter is created");
    let mut publisher = early
        .publish_subscribe(&cached)
        .expect("the early adapter's endpoints open");
    for n in 0..cached.settings.qos.depth {
        publisher
            .publish(SampleBytesRef {
                header: NO_HEADER,
                payload: &n.to_ne_bytes(),
            })
            .expect("publishing succeeds");
    }

    description.settings.qos.history = History::KeepAll;
    let mut late =
        RmwZenohAdapter::create(rmw_zenoh_config(), &config).expect("the late adapter is created");
    let mut subscriber = late
        .publish_subscribe(&description)
        .expect("the late adapter's endpoints open");

    let expected: Vec<Vec<u8>> = (OVERFLOW..cached.settings.qos.depth)
        .map(|n| n.to_ne_bytes().to_vec())
        .collect();
    let mut taken = Vec::new();
    retry(
        || {
            while let Some(bytes) = take(&mut subscriber) {
                taken.push(bytes.payload);
            }
            match taken.last() == expected.last() {
                true => Ok(()),
                false => Err("the last message has not arrived"),
            }
        },
        TIMEOUT,
    )
    .expect("the history reaches the late adapter");
    assert_that!(taken, eq expected);
}

#[test]
fn messages_without_a_foreign_attachment_are_skipped() {
    let mut fixture = RmwZenohFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::PublishSubscribe);
    let mut own = adapter
        .publish_subscribe(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);
    let own_gid = retry(
        || {
            remote
                .emulator
                .tokens()
                .iter()
                .find_map(|key| match Token::parse(key).expect("the token parses") {
                    token
                        if token.kind == EntityKind::Publisher
                            && token.zid != remote.emulator.session.zid().to_string() =>
                    {
                        Some(Gid::from_token_key(key))
                    }
                    _ => None,
                })
                .ok_or("the adapter's publisher is not seen")
        },
        TIMEOUT,
    )
    .expect("the adapter's publisher is seen");

    let payload = remote.encode(&remote.value(VALUE));
    let own_message_info = MessageInfo {
        sequence_number: 1,
        source_timestamp: SOURCE_TIMESTAMP,
        gid: own_gid,
    };
    for attachment in [
        None,
        Some(MALFORMED.to_vec()),
        Some(own_message_info.encode()),
    ] {
        remote
            .publisher
            .put(payload.clone())
            .attachment(attachment)
            .wait()
            .expect("the message is published");
    }
    remote.send(remote.value(VALUE));

    let outcomes: Vec<_> = (0..4).map(|_| next(&mut own)).collect();
    assert_that!(outcomes, eq vec![TakeOutcome::Skipped, TakeOutcome::Skipped, TakeOutcome::Skipped, TakeOutcome::Taken(())]);
}

#[test]
fn the_remote_endpoints_receive_the_reliability_of_the_topic() {
    for (reliability, expected) in [
        (Reliability::Reliable, zenoh::qos::Reliability::Reliable),
        (Reliability::BestEffort, zenoh::qos::Reliability::BestEffort),
    ] {
        let mut fixture = RmwZenohFixture::new();
        let mut adapter = fixture.adapter();
        let remote = fixture.remote_endpoints(MessagingPattern::PublishSubscribe);
        let mut description = string_topic(CHATTER);
        description.settings.qos.reliability = reliability;
        let mut own = adapter
            .publish_subscribe(&description)
            .expect("the adapter's endpoints open");

        assert_that!(published(&mut own, &remote, NO_HEADER).reliability(), eq expected);
    }
}

#[test]
fn transient_local_endpoints_are_detected_and_number_their_messages() {
    let mut fixture = RmwZenohFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::PublishSubscribe);
    let mut description = string_topic(CHATTER);
    description.settings.qos.durability = Durability::TransientLocal;
    let mut own = adapter
        .publish_subscribe(&description)
        .expect("the adapter's endpoints open");

    for entities in [ADVANCED_PUBLISHERS, ADVANCED_SUBSCRIBERS] {
        let key = format!("{}/{entities}", remote.publisher.key_expr());
        retry(
            || match remote
                .emulator
                .session
                .liveliness()
                .get(&key)
                .wait()
                .expect("the tokens are queried")
                .iter()
                .count()
            {
                1 => Ok(()),
                _ => Err("the detection token is not seen"),
            },
            TIMEOUT,
        )
        .expect("the detection token is seen");
    }
    let sample = published(&mut own, &remote, NO_HEADER);
    assert_that!(sample.source_info().is_some(), eq true);
}

#[test]
fn every_endpoint_has_its_own_entity_id() {
    let domain_id = domain_id();
    let emulator = Emulator::new(domain_id);
    let mut adapter = adapter(domain_id, zenoh_config());
    let _first = adapter
        .publish_subscribe(&string_topic(CHATTER))
        .expect("the adapter's endpoints open");
    let _second = adapter
        .publish_subscribe(&string_topic(CHATTER))
        .expect("the adapter's endpoints open");

    let keys = retry(
        || match emulator.tokens() {
            keys if keys.len() == GATEWAY_TOKENS => Ok(keys),
            _ => Err("the gateway's tokens are not seen"),
        },
        TIMEOUT,
    )
    .expect("the gateway's tokens are seen");
    let entity_ids: BTreeSet<String> = keys
        .iter()
        .map(|key| Token::parse(key).expect("the token parses").entity_id)
        .collect();
    assert_that!(entity_ids.len(), eq GATEWAY_TOKENS);
}

#[test]
fn a_subscription_keeps_the_newest_depth_messages_unless_it_keeps_all() {
    for (history, first_kept) in [(History::KeepLast, OVERFLOW), (History::KeepAll, 0)] {
        let mut fixture = RmwZenohFixture::new();
        let mut adapter = fixture.adapter();
        let remote = fixture.remote_endpoints(MessagingPattern::PublishSubscribe);
        let mut description = string_topic(CHATTER);
        description.settings.qos.history = history;
        let mut own = adapter
            .publish_subscribe(&description)
            .expect("the adapter's endpoints open");
        let mut barrier = adapter
            .publish_subscribe(&string_topic(BARRIER))
            .expect("the adapter's endpoints open");
        let marker = remote
            .emulator
            .session
            .declare_publisher(topic_key(
                fixture.domain_id,
                &TopicInfo {
                    name: BARRIER.to_string(),
                    type_name: STRING_TYPE.to_string(),
                    type_hash: STRING_HASH.to_string(),
                    qos: description.settings.qos,
                },
            ))
            .wait()
            .expect("the marker's publisher is declared");
        assert_that!(remote.sync(TIMEOUT), eq true);
        retry(
            || match marker
                .matching_status()
                .wait()
                .expect("the matching status is read")
                .matching()
            {
                true => Ok(()),
                false => Err("the marker's publisher is not matched"),
            },
            TIMEOUT,
        )
        .expect("the marker's publisher is matched");
        let sent = description.settings.qos.depth + OVERFLOW;

        for n in 0..sent {
            remote.send(remote.value(n as u64));
        }
        marker
            .put(remote.encode(&remote.value(VALUE)))
            .attachment(
                MessageInfo {
                    sequence_number: 1,
                    source_timestamp: SOURCE_TIMESTAMP,
                    gid: remote.gid,
                }
                .encode(),
            )
            .wait()
            .expect("the marker is published");
        retry(
            || take(&mut barrier).ok_or("the marker has not arrived"),
            TIMEOUT,
        )
        .expect("the marker reaches the adapter after the messages");

        let taken: Vec<String> = core::iter::from_fn(|| take(&mut own))
            .map(|bytes| remote.decode(&bytes.payload))
            .collect();
        let expected: Vec<String> = (first_kept..sent).map(|n| remote.value(n as u64)).collect();
        assert_that!(taken, eq expected);
    }
}

#[test]
fn a_late_publisher_is_asked_for_its_history() {
    let mut fixture = RmwZenohFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::PublishSubscribe);
    let mut description = string_topic(CHATTER);
    description.settings.qos.durability = Durability::TransientLocal;
    let mut own = adapter
        .publish_subscribe(&description)
        .expect("the adapter's endpoints open");

    let key = remote.publisher.key_expr();
    let publisher = remote
        .emulator
        .session
        .declare_publisher(key)
        .allowed_destination(Locality::SessionLocal)
        .advanced()
        .cache(CacheConfig::default())
        .sample_miss_detection(MissDetectionConfig::default())
        .wait()
        .expect("the late publisher is declared");
    publisher
        .put(PAYLOAD)
        .attachment(
            MessageInfo {
                sequence_number: 1,
                source_timestamp: SOURCE_TIMESTAMP,
                gid: remote.gid,
            }
            .encode(),
        )
        .wait()
        .expect("the message is cached");
    let _token = remote
        .emulator
        .session
        .liveliness()
        .declare_token(format!(
            "{key}/@adv/pub/{}/{}/_",
            publisher.id().zid(),
            publisher.id().eid()
        ))
        .wait()
        .expect("the late publisher is announced");

    let taken = retry(|| take(&mut own).ok_or("no message arrived"), TIMEOUT)
        .expect("the history of the late publisher reaches the adapter");
    assert_that!(taken.payload, eq PAYLOAD.to_vec());
}

fn next_response<E: RequestResponseEndpoints>(
    endpoints: &mut E,
    held: ClientRequestId,
) -> TakeOutcome<(ClientRequestId, ResponseKind)> {
    retry(
        || {
            let mut bytes = SampleBytes::default();
            let bytes = &mut bytes;
            match endpoints
                .take_response(move |id: ClientRequestId| (id == held).then_some(bytes))
                .expect("taking succeeds")
            {
                TakeOutcome::Empty => Err("no response arrived"),
                outcome => Ok(outcome),
            }
        },
        TIMEOUT,
    )
    .expect("a response arrives")
}

fn received_request(remote: &RemoteServiceEndpoints) -> i64 {
    retry(
        || {
            remote
                .receive_request()
                .map(|(sequence_number, _)| sequence_number)
                .ok_or("no request arrived")
        },
        TIMEOUT,
    )
    .expect("the request reaches the remote endpoints")
}

fn send_request_to<E: RequestResponseEndpoints>(
    endpoints: &mut E,
    remote: &RemoteServiceEndpoints,
    id: ClientRequestId,
) {
    endpoints
        .send_request(
            id,
            SampleBytesRef {
                header: NO_HEADER,
                payload: &remote.encode_request(&remote.request(VALUE)),
            },
        )
        .expect("sending the request succeeds");
}

fn responses<E: RequestResponseEndpoints>(
    endpoints: &mut E,
    held: ClientRequestId,
    takes: usize,
) -> Vec<(ClientRequestId, ResponseKind)> {
    (0..takes)
        .filter_map(|_| match next_response(endpoints, held) {
            TakeOutcome::Taken(taken) => Some(taken),
            _ => None,
        })
        .collect()
}

fn opened(
    adapter: &mut SharedAdapter,
    remote: &RemoteServiceEndpoints,
) -> endpoints::RequestResponseEndpoints {
    let since = generation(&adapter.0);
    let own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    heard(&adapter.0, since);
    own
}

fn woken(source: &WakeSource) {
    retry(
        || match source.woken() {
            true => Ok(()),
            false => Err("the adapter was not woken"),
        },
        TIMEOUT,
    )
    .expect("the adapter is woken");
}

#[test]
fn request_and_reply_attachments_carry_the_sequence_number_and_gid_of_the_client() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let sequence_number = remote.send_request(remote.request(VALUE));
    let mut taken = SampleBytes::default();
    let id = retry(
        || match own.take_request(&mut taken).expect("taking succeeds") {
            TakeOutcome::Taken(id) => Ok(id),
            _ => Err("no request arrived"),
        },
        TIMEOUT,
    )
    .expect("the request reaches the adapter");
    let sent = MessageInfo {
        sequence_number,
        source_timestamp: SOURCE_TIMESTAMP,
        gid: remote.gid,
    };
    assert_that!(taken.header, eq bytes_of(&RosHeader::from(&sent)));

    own.send_response(
        &id,
        SampleBytesRef {
            header: NO_HEADER,
            payload: PAYLOAD,
        },
    )
    .expect("sending the response succeeds");
    let reply = retry(
        || {
            remote.replies.borrow()[0]
                .1
                .try_recv()
                .expect("the reply channel is open")
                .ok_or("no reply arrived")
        },
        TIMEOUT,
    )
    .expect("the reply reaches the remote endpoints");
    let replied = MessageInfo::decode(
        &reply
            .result()
            .expect("the reply is a response")
            .attachment()
            .expect("the reply has an attachment")
            .to_bytes(),
    )
    .expect("the attachment decodes");
    assert_that!(
        (replied.sequence_number, replied.gid),
        eq(sequence_number, remote.gid)
    );

    let ids = ClientRequestIds::new();
    send_request_to(&mut own, &remote, ids.next());
    let query = retry(
        || {
            remote
                .queryable
                .try_recv()
                .expect("the queryable is open")
                .ok_or("no request arrived")
        },
        TIMEOUT,
    )
    .expect("the request reaches the remote endpoints");
    let own_gid = retry(
        || {
            remote
                .emulator
                .tokens()
                .iter()
                .find_map(|key| match Token::parse(key).expect("the token parses") {
                    token
                        if token.kind == EntityKind::ServiceClient
                            && token.zid != remote.emulator.session.zid().to_string() =>
                    {
                        Some(Gid::from_token_key(key))
                    }
                    _ => None,
                })
                .ok_or("the adapter's client is not seen")
        },
        TIMEOUT,
    )
    .expect("the adapter's client is seen");
    let requested = MessageInfo::decode(
        &query
            .attachment()
            .expect("the request has an attachment")
            .to_bytes(),
    )
    .expect("the attachment decodes");
    assert_that!((requested.sequence_number, requested.gid), eq(1, own_gid));
}

#[test]
fn the_first_of_two_replies_ends_the_stream_and_the_second_is_dropped() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let first = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let second = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(first.description())
        .expect("the adapter's endpoints open");
    let ids = ClientRequestIds::new();
    let id = ids.next();

    send_request_to(&mut own, &first, id);
    for remote in [&first, &second] {
        let sequence_number = received_request(remote);
        remote.send_response(sequence_number, remote.response(VALUE));
        remote.end_response_stream(sequence_number);
    }

    assert_that!(responses(&mut own, id, 4), eq vec![(id, ResponseKind::Response), (id, ResponseKind::End)]);
}

#[test]
fn error_replies_and_replies_without_the_sequence_number_and_gid_of_a_request_are_dropped() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    let ids = ClientRequestIds::new();
    let id = ids.next();

    send_request_to(&mut own, &remote, id);
    let sequence_number = received_request(&remote);
    {
        let taken = remote.taken.borrow();
        let (message_info, query) = taken.get(&sequence_number).expect("the request was taken");
        for attachment in [
            None,
            Some(
                MessageInfo {
                    sequence_number: sequence_number + 1,
                    ..*message_info
                }
                .encode(),
            ),
            Some(
                MessageInfo {
                    gid: remote.gid,
                    ..*message_info
                }
                .encode(),
            ),
        ] {
            query
                .reply(query.key_expr().clone(), PAYLOAD)
                .attachment(attachment)
                .wait()
                .expect("the reply is sent");
        }
        query
            .reply_err(PAYLOAD)
            .wait()
            .expect("the error reply is sent");
    }
    remote.send_response(sequence_number, remote.response(VALUE));
    remote.end_response_stream(sequence_number);

    assert_that!(responses(&mut own, id, 6), eq vec![(id, ResponseKind::Response), (id, ResponseKind::End)]);
}

#[test]
fn a_request_no_server_answers_ends_its_stream_and_wakes_the_adapter() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = opened(&mut adapter, &remote);
    let source = WakeSource::new();
    adapter.attach(source.wake.clone());
    let ids = ClientRequestIds::new();
    let id = ids.next();

    send_request_to(&mut own, &remote, id);
    let sequence_number = received_request(&remote);
    assert_that!(source.woken(), eq false);
    remote.end_response_stream(sequence_number);

    woken(&source);
    assert_that!(next_response(&mut own, id), eq TakeOutcome::Taken((id, ResponseKind::End)));
}

#[test]
fn an_adapter_is_woken_by_a_request() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let _own = opened(&mut adapter, &remote);
    let source = WakeSource::new();
    adapter.attach(source.wake.clone());
    assert_that!(source.woken(), eq false);
    assert_that!(remote.sync(TIMEOUT), eq true);

    remote.send_request(remote.request(VALUE));

    woken(&source);
}

#[test]
fn an_adapter_is_woken_by_a_response() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = opened(&mut adapter, &remote);
    let source = WakeSource::new();
    adapter.attach(source.wake.clone());
    let ids = ClientRequestIds::new();

    send_request_to(&mut own, &remote, ids.next());
    let sequence_number = received_request(&remote);
    assert_that!(source.woken(), eq false);
    remote.send_response(sequence_number, remote.response(VALUE));

    woken(&source);
}

#[test]
fn every_service_endpoint_has_its_own_entity_id() {
    let domain_id = domain_id();
    let emulator = Emulator::new(domain_id);
    let mut adapter = adapter(domain_id, zenoh_config());
    let _first = adapter
        .request_response(&add_two_ints())
        .expect("the adapter's endpoints open");
    let _second = adapter
        .request_response(&add_two_ints())
        .expect("the adapter's endpoints open");

    let keys = retry(
        || match emulator.tokens() {
            keys if keys.len() == GATEWAY_TOKENS => Ok(keys),
            _ => Err("the gateway's tokens are not seen"),
        },
        TIMEOUT,
    )
    .expect("the gateway's tokens are seen");
    let tokens: Vec<Token> = keys
        .iter()
        .map(|key| Token::parse(key).expect("the token parses"))
        .collect();
    let entity_ids: BTreeSet<&str> = tokens
        .iter()
        .map(|token| token.entity_id.as_str())
        .collect();
    assert_that!(entity_ids.len(), eq GATEWAY_TOKENS);
    for kind in [EntityKind::ServiceServer, EntityKind::ServiceClient] {
        assert_that!(tokens.iter().filter(|token| token.kind == kind).count(), eq ENDPOINTS_PER_KIND);
    }
}

struct Declining;

impl<'a> SampleDestination<'a> for Declining {
    fn for_lengths(self, _: SampleLengths) -> Option<SampleBytesRefMut<'a>> {
        None
    }
}

fn next_request<E: RequestResponseEndpoints>(endpoints: &mut E) -> TakeOutcome<E::ServerRequestId> {
    retry(
        || match endpoints
            .take_request(&mut SampleBytes::default())
            .expect("taking succeeds")
        {
            TakeOutcome::Empty => Err("no request arrived"),
            outcome => Ok(outcome),
        },
        TIMEOUT,
    )
    .expect("a request arrives")
}

fn next_message(remote: &RemoteServiceEndpoints) -> (i64, ResponseMessage<i64>) {
    retry(
        || remote.receive_response().ok_or("no response arrived"),
        TIMEOUT,
    )
    .expect("a response arrives")
}

#[test]
fn a_reply_with_the_sequence_number_of_another_request_is_dropped() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    let ids = ClientRequestIds::new();
    let first = ids.next();
    let second = ids.next();

    send_request_to(&mut own, &remote, first);
    send_request_to(&mut own, &remote, second);
    let first_sequence_number = received_request(&remote);
    let second_sequence_number = received_request(&remote);
    {
        let taken = remote.taken.borrow();
        let (message_info, query) = taken
            .get(&first_sequence_number)
            .expect("the request was taken");
        query
            .reply(
                query.key_expr().clone(),
                remote.encode_response(&remote.response(VALUE)),
            )
            .attachment(
                MessageInfo {
                    sequence_number: second_sequence_number,
                    ..*message_info
                }
                .encode(),
            )
            .wait()
            .expect("the reply is sent");
    }
    remote.send_response(second_sequence_number, remote.response(OTHER_VALUE));

    let outcomes: Vec<_> = (0..3)
        .map(|_| {
            retry(
                || {
                    let mut bytes = SampleBytes::default();
                    let destination = {
                        let bytes = &mut bytes;
                        move |id: ClientRequestId| (id == second).then_some(bytes)
                    };
                    match own.take_response(destination).expect("taking succeeds") {
                        TakeOutcome::Empty => Err("no response arrived"),
                        outcome => Ok((outcome, bytes.payload)),
                    }
                },
                TIMEOUT,
            )
            .expect("a response arrives")
        })
        .filter_map(|(outcome, payload)| match outcome {
            TakeOutcome::Taken(taken) => Some((taken, payload)),
            _ => None,
        })
        .collect();
    assert_that!(outcomes, eq vec![
        (
            (second, ResponseKind::Response),
            remote.encode_response(&remote.response(OTHER_VALUE)),
        ),
        ((second, ResponseKind::End), vec![]),
    ]);
}

#[test]
fn requests_without_an_attachment_or_a_payload_are_skipped() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let key = remote.querier.key_expr().clone();
    let _without_attachment = remote
        .emulator
        .session
        .get(key.clone())
        .payload(remote.encode_request(&remote.request(VALUE)))
        .target(QueryTarget::AllComplete)
        .allowed_destination(Locality::Remote)
        .wait()
        .expect("the request without an attachment is sent");
    let _without_payload = remote
        .emulator
        .session
        .get(key)
        .attachment(
            MessageInfo {
                sequence_number: 0,
                source_timestamp: SOURCE_TIMESTAMP,
                gid: remote.gid,
            }
            .encode(),
        )
        .target(QueryTarget::AllComplete)
        .allowed_destination(Locality::Remote)
        .wait()
        .expect("the request without a payload is sent");
    let sequence_number = remote.send_request(remote.request(VALUE));

    let outcomes: Vec<_> = (0..3).map(|_| next_request(&mut own)).collect();
    assert_that!(outcomes, eq vec![
        TakeOutcome::Skipped,
        TakeOutcome::Skipped,
        TakeOutcome::Taken((remote.gid, sequence_number)),
    ]);
}

#[test]
fn a_second_response_to_a_request_is_dropped_and_the_first_ends_the_query() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let sequence_number = remote.send_request(remote.request(VALUE));
    let TakeOutcome::Taken(id) = next_request(&mut own) else {
        panic!("the request is taken");
    };
    for value in [VALUE, OTHER_VALUE] {
        own.send_response(
            &id,
            SampleBytesRef {
                header: NO_HEADER,
                payload: &remote.encode_response(&remote.response(value)),
            },
        )
        .expect("sending the response succeeds");
    }

    let messages: Vec<_> = (0..2).map(|_| next_message(&remote)).collect();
    assert_that!(messages, eq vec![
        (sequence_number, ResponseMessage::Response(remote.response(VALUE))),
        (sequence_number, ResponseMessage::End),
    ]);
}

#[test]
fn ending_a_request_without_a_response_ends_its_query() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let sequence_number = remote.send_request(remote.request(VALUE));
    let TakeOutcome::Taken(id) = next_request(&mut own) else {
        panic!("the request is taken");
    };
    own.end_response_stream(id)
        .expect("ending the response stream succeeds");

    assert_that!(
        next_message(&remote),
        eq(sequence_number, ResponseMessage::End)
    );
}

#[test]
fn a_declined_response_still_ends_its_stream() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    let ids = ClientRequestIds::new();
    let id = ids.next();

    send_request_to(&mut own, &remote, id);
    let sequence_number = received_request(&remote);
    remote.send_response(sequence_number, remote.response(VALUE));

    let declined = retry(
        || match own
            .take_response(|_: ClientRequestId| Some(Declining))
            .expect("taking succeeds")
        {
            TakeOutcome::Empty => Err("no response arrived"),
            outcome => Ok(outcome),
        },
        TIMEOUT,
    )
    .expect("a response arrives");
    assert_that!(declined, eq TakeOutcome::Declined);
    assert_that!(next_response(&mut own, id), eq TakeOutcome::Taken((id, ResponseKind::End)));
}

#[test]
fn a_request_with_the_sequence_number_and_gid_of_a_taken_one_is_skipped() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let sequence_number = remote.send_request(remote.request(VALUE));
    remote.sequence_number.set(sequence_number - 1);
    remote.send_request(remote.request(OTHER_VALUE));
    let outcomes: Vec<_> = (0..2).map(|_| next_request(&mut own)).collect();
    assert_that!(outcomes, eq vec![TakeOutcome::Taken((remote.gid, sequence_number)), TakeOutcome::Skipped]);

    own.send_response(
        &(remote.gid, sequence_number),
        SampleBytesRef {
            header: NO_HEADER,
            payload: &remote.encode_response(&remote.response(VALUE)),
        },
    )
    .expect("sending the response succeeds");
    assert_that!(
        next_message(&remote),
        eq(
            sequence_number,
            ResponseMessage::Response(remote.response(VALUE))
        )
    );
}

#[test]
fn a_request_above_the_depth_ends_the_oldest_untaken_request() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let mut own = adapter
        .request_response(remote.description())
        .expect("the adapter's endpoints open");
    assert_that!(remote.sync(TIMEOUT), eq true);

    let oldest = remote.send_request(remote.request(VALUE));
    for _ in 0..remote.description.settings.qos.depth {
        remote.send_request(remote.request(VALUE));
    }

    assert_that!(next_message(&remote), eq(oldest, ResponseMessage::End));
    assert_that!(next_request(&mut own), eq TakeOutcome::Taken((remote.gid, oldest + 1)));
}

#[test]
fn dropped_endpoints_withdraw_their_tokens_and_their_server() {
    let mut fixture = RmwZenohServiceFixture::new();
    let mut adapter = fixture.adapter();
    let remote = fixture.remote_endpoints(MessagingPattern::RequestResponse);
    let since = generation(&adapter.0);
    let own = opened(&mut adapter, &remote);
    assert_that!(remote.sync(TIMEOUT), eq true);

    drop(own);

    heard(&adapter.0, since + TOKENS);
    retry(
        || match remote
            .querier
            .matching_status()
            .wait()
            .expect("the matching status is read")
            .matching()
        {
            true => Err("the querier is still matched"),
            false => Ok(()),
        },
        TIMEOUT,
    )
    .expect("the adapter's queryable is withdrawn");
}
