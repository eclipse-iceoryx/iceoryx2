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
use std::collections::BTreeSet;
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
    Adapter, EndpointTypes, PublishSubscribeEndpoints, SampleBytes, SampleBytesRef, TakeOutcome,
    UnsupportedEndpoints,
};
use iceoryx2_link_backend::{Reactive, WakeHandle};
use iceoryx2_link_conformance_tests::fixture::{AdapterFixture, Describable, PropagatesMessages};
use iceoryx2_link_conformance_tests::testing::retry;
use zenoh::Wait;
use zenoh::handlers::FifoChannelHandler;
use zenoh::liveliness::LivelinessToken;
use zenoh::pubsub::{Publisher, Subscriber};
use zenoh::sample::{Locality, Sample};
use zenoh_ext::{AdvancedPublisherBuilderExt, CacheConfig, MissDetectionConfig};

use crate::discovery_tests::{
    CHATTER, Emulator, STRING_HASH, STRING_TYPE, TIMEOUT, adapter, domain_id, string_topic,
    zenoh_config,
};

const NODE_ID: &str = "0";
const PUBLISHER_ID: &str = "10";
const SUBSCRIPTION_ID: &str = "11";
const ROOT: &str = "/";
const NODE_NAME: &str = "talker";
const CDR_LE: [u8; 4] = [0x00, 0x01, 0x00, 0x00];
const SOURCE_TIMESTAMP: i64 = 0x18ea_b628_1944_cf1f;
const VALUE: u64 = 7;
const NO_HEADER: &[u8] = &[];
const HEADER: RosHeader = RosHeader {
    gid: [0x2a; 16],
    source_timestamp_ns: SOURCE_TIMESTAMP,
    sequence_number: 18,
};
const TIMESTAMPING_KEY: &str = "timestamping/enabled";
const ENABLED: &str = "true";
const PAYLOAD: &[u8] = b"payload";
const MALFORMED: [u8; 3] = [1, 2, 3];
const OVERFLOW: usize = 3;
const GATEWAY_TOKENS: usize = 5;
const ADVANCED_PUBLISHERS: &str = "@adv/pub/**";
const ADVANCED_SUBSCRIBERS: &str = "@adv/sub/**";
const BARRIER: &str = "/barrier";
const TOKENS: u64 = 2;

pub struct SharedAdapter(Rc<RefCell<RmwZenohAdapter>>);

impl Adapter for SharedAdapter {
    type ListError = ListError;
    type OpenError = OpenError;
    type EndpointSettings = EndpointSettings;
    type EndpointTypes = EndpointTypes<MessageType>;
    type PublishSubscribeEndpoints = endpoints::PublishSubscribeEndpoints;
    type RequestResponseEndpoints = UnsupportedEndpoints;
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
    ) -> Result<UnsupportedEndpoints, OpenError> {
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
        remote.heard(since);
        remote
    }

    fn heard(&self, since: u64) {
        retry(
            || match generation(&self.adapter) == since + TOKENS {
                true => Ok(()),
                false => Err("the adapter has not heard every token"),
            },
            TIMEOUT,
        )
        .expect("the adapter hears every token");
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
        self.heard(since);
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
