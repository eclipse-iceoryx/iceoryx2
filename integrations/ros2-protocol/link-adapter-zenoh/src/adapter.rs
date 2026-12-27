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
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use iceoryx2_bb_elementary::generation::{Generation, GenerationCounter};
use iceoryx2_link_adapter::{Adapter, EndpointTypes, UnsupportedEndpoints};
use iceoryx2_link_backend::{Reactive, WakeHandle};
use iceoryx2_log::{fail, origin, warn};
use zenoh::liveliness::LivelinessToken;
use zenoh::pubsub::Subscriber;
use zenoh::qos::CongestionControl;
use zenoh::query::{ConsolidationMode, QueryTarget};
use zenoh::sample::{Locality, Sample, SampleKind};
use zenoh::{Session, Wait};
use zenoh_ext::{
    AdvancedPublisherBuilderExt, AdvancedSubscriberBuilderExt, CacheConfig, HistoryConfig,
    MissDetectionConfig, RecoveryConfig,
};

use crate::codec::{
    Durability, EntityKind, Gid, History, NodeInfo, Reliability, Token, TopicInfo, TypeName,
    liveliness_subscription_key, topic_key,
};
use crate::endpoint_description::{
    EndpointDescription, EndpointName, EndpointSettings, MessageType,
};
use crate::endpoints;
use crate::graph::{Endpoint, Graph};

const DOMAIN_ID_VARIABLE: &str = "ROS_DOMAIN_ID";
const DEFAULT_DOMAIN_ID: usize = 0;
const ROOT_NAMESPACE: &str = "/";
const NAMESPACE_SEPARATOR: char = '/';
const NAME_UNDERSCORE: char = '_';
const DEFAULT_NODE_NAMESPACE: &str = ROOT_NAMESPACE;
const DEFAULT_NODE_NAME: &str = "iceoryx2_link_gateway";
const NODE_ID: &str = "0";
const NODE_ENTITY_ID: &str = "0";
const NODE_ENCLAVE: &str = "/";
const FIRST_ENTITY_ID: usize = 1;
const SAMPLE_MISS_HEARTBEAT: Duration = Duration::from_millis(500);
const HISTORY_QUERY_TIMEOUT: Duration = Duration::from_millis(u64::MAX);
const SERVICE_QUERY_TIMEOUT: Duration = Duration::from_millis(600_000);
const INTERNAL_TOPICS: [&str; 2] = ["/rosout", "/parameter_events"];
const INTERNAL_SERVICE_TYPES: [&str; 2] =
    ["rcl_interfaces/srv/", "type_description_interfaces/srv/"];

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CreationError {
    Session,
    Subscriber,
    NodeToken,
    InvalidNode,
}

impl core::fmt::Display for CreationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "CreationError::{self:?}")
    }
}

impl core::error::Error for CreationError {}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ListError {
    Graph,
}

impl core::fmt::Display for ListError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "ListError::{self:?}")
    }
}

impl core::error::Error for ListError {}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum OpenError {
    UnsupportedPattern,
    TypeName,
    Publisher,
    Subscriber,
    Queryable,
    Querier,
    Token,
}

impl core::fmt::Display for OpenError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "OpenError::{self:?}")
    }
}

impl core::error::Error for OpenError {}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Config {
    pub domain_id: usize,
    pub node_namespace: String,
    pub node_name: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            domain_id: DEFAULT_DOMAIN_ID,
            node_namespace: DEFAULT_NODE_NAMESPACE.to_string(),
            node_name: DEFAULT_NODE_NAME.to_string(),
        }
    }
}

impl Config {
    /// The default config with the domain id from `ROS_DOMAIN_ID`.
    pub fn from_env() -> Self {
        let origin = origin!("Config::from_env");

        let domain_id = match std::env::var(DOMAIN_ID_VARIABLE) {
            Ok(value) => value.parse().unwrap_or_else(|_| {
                warn!(
                    from origin,
                    "{} '{}' is not a domain id, using {}",
                    DOMAIN_ID_VARIABLE,
                    value,
                    DEFAULT_DOMAIN_ID
                );
                DEFAULT_DOMAIN_ID
            }),
            Err(_) => DEFAULT_DOMAIN_ID,
        };
        Self {
            domain_id,
            ..Self::default()
        }
    }
}

/// An [`Adapter`] to a ROS 2 graph on `rmw_zenoh_cpp`.
pub struct RmwZenohAdapter {
    wake: Arc<Mutex<Option<WakeHandle>>>,
    pub(crate) graph: Arc<Mutex<Graph>>,
    generation: Arc<GenerationCounter>,
    node: Token,
    next_entity_id: usize,
    _node_token: LivelinessToken,
    _subscriber: Subscriber<()>,
    session: Session,
}

impl RmwZenohAdapter {
    pub fn create(zenoh_config: zenoh::Config, config: &Config) -> Result<Self, CreationError> {
        let origin = origin!("RmwZenohAdapter::create");

        let valid_namespace = config.node_namespace == ROOT_NAMESPACE
            || config
                .node_namespace
                .strip_prefix(NAMESPACE_SEPARATOR)
                .is_some_and(|tokens| tokens.split(NAMESPACE_SEPARATOR).all(is_name_token));
        if !valid_namespace || !is_name_token(&config.node_name) {
            fail!(
                from origin,
                with CreationError::InvalidNode,
                "The node '{}' in the namespace '{}' breaks the rmw naming rules",
                config.node_name,
                config.node_namespace
            );
        }

        let session = fail!(
            from origin,
            when zenoh::open(zenoh_config).wait(),
            with CreationError::Session,
            "Failed to open the zenoh session"
        );

        let wake = Arc::new(Mutex::new(None));
        let graph = Arc::new(Mutex::new(Graph::default()));
        let generation = Arc::new(GenerationCounter::new());
        let subscriber = fail!(
            from origin,
            when session
                .liveliness()
                .declare_subscriber(liveliness_subscription_key(config.domain_id))
                .history(true)
                .callback({
                    let wake = wake.clone();
                    let graph = graph.clone();
                    let generation = generation.clone();
                    move |sample: Sample| {
                        let key = sample.key_expr().as_str();
                        let token = match sample.kind() {
                            SampleKind::Put => match Token::parse(key) {
                                Ok(token) => Some(token),
                                Err(error) => {
                                    warn!(from origin, "Skipping the token {} that does not parse: {}", key, error);
                                    return;
                                }
                            },
                            SampleKind::Delete => None,
                        };
                        let Ok(mut graph) = graph.lock() else {
                            warn!(from origin, "Skipping the token {} on a poisoned graph", key);
                            return;
                        };
                        let changed = match token {
                            Some(token) => graph.put(key, token),
                            None => graph.delete(key),
                        };
                        drop(graph);
                        if changed {
                            generation.advance();
                            signal(&wake);
                        }
                    }
                })
                .wait(),
            with CreationError::Subscriber,
            "Failed to subscribe to the liveliness tokens of domain {}", config.domain_id
        );

        let node = Token {
            zid: session.zid().to_string(),
            node_id: NODE_ID.to_string(),
            entity_id: NODE_ENTITY_ID.to_string(),
            kind: EntityKind::Node,
            node: NodeInfo {
                domain_id: config.domain_id,
                enclave: NODE_ENCLAVE.to_string(),
                namespace: config.node_namespace.clone(),
                name: config.node_name.clone(),
            },
            topic: None,
        };
        let node_token = fail!(
            from origin,
            when session.liveliness().declare_token(node.key()).wait(),
            with CreationError::NodeToken,
            "Failed to declare the liveliness token of the node {}", config.node_name
        );

        Ok(Self {
            wake,
            graph,
            generation,
            node,
            next_entity_id: FIRST_ENTITY_ID,
            _node_token: node_token,
            _subscriber: subscriber,
            session,
        })
    }

    /// Whether the session is connected to a zenoh router.
    pub fn is_connected_to_router(&self) -> bool {
        self.session.info().routers_zid().wait().next().is_some()
    }
}

fn is_name_token(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|first| !first.is_ascii_digit())
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == NAME_UNDERSCORE)
}

fn single_type(origin: &str, name: &str, endpoint: &Endpoint) -> Option<TypeName> {
    if endpoint.types.len() > 1 {
        warn!(
            from origin,
            "'{}' has {} types and is not listed",
            name,
            endpoint.types.len()
        );
        return None;
    }
    match TypeName::from_rmw(&endpoint.info.type_name) {
        Ok(type_name) => Some(type_name),
        Err(error) => {
            warn!(
                from origin,
                "'{}' has the type '{}' which is no rmw type name and is not listed: {}",
                name,
                endpoint.info.type_name,
                error
            );
            None
        }
    }
}

impl Adapter for RmwZenohAdapter {
    type ListError = ListError;
    type OpenError = OpenError;
    type EndpointSettings = EndpointSettings;
    type EndpointTypes = EndpointTypes<MessageType>;
    type PublishSubscribeEndpoints = endpoints::PublishSubscribeEndpoints;
    type RequestResponseEndpoints = endpoints::RequestResponseEndpoints;
    type EventEndpoints = UnsupportedEndpoints;

    fn generation(&self) -> Generation {
        self.generation.current()
    }

    fn endpoints(
        &self,
        callback: &mut dyn FnMut(&EndpointDescription),
    ) -> Result<(), Self::ListError> {
        let origin = origin!("RmwZenohAdapter::endpoints");

        let own = self.session.zid().to_string();
        let graph = fail!(
            from origin,
            when self.graph.lock(),
            with ListError::Graph,
            "Failed to lock the poisoned graph"
        )
        .clone();
        let (topics, services) = graph.endpoints(|token| token.zid != own);

        for (name, endpoint) in topics {
            if INTERNAL_TOPICS.contains(&name) {
                continue;
            }
            let Some(type_name) = single_type(origin, name, &endpoint) else {
                continue;
            };
            callback(&EndpointDescription {
                settings: EndpointSettings {
                    name: EndpointName::Topic(name.to_string()),
                    qos: endpoint.info.qos,
                },
                types: EndpointTypes::PublishSubscribe(MessageType {
                    type_name: type_name.ros(),
                    type_hash: endpoint.info.type_hash.clone(),
                }),
            });
        }

        for (name, endpoint) in services {
            let Some(type_name) = single_type(origin, name, &endpoint) else {
                continue;
            };
            let request = type_name.request();
            if INTERNAL_SERVICE_TYPES
                .iter()
                .any(|prefix| request.starts_with(prefix))
                || TypeName::from_ros(&request)
                    .ok()
                    .and_then(|request| request.service())
                    .is_none()
            {
                continue;
            }
            callback(&EndpointDescription {
                settings: EndpointSettings {
                    name: EndpointName::Service(name.to_string()),
                    qos: endpoint.info.qos,
                },
                types: EndpointTypes::RequestResponse {
                    request: MessageType {
                        type_name: request,
                        type_hash: endpoint.info.type_hash.clone(),
                    },
                    response: MessageType {
                        type_name: type_name.response(),
                        type_hash: endpoint.info.type_hash.clone(),
                    },
                },
            });
        }
        Ok(())
    }

    fn publish_subscribe(
        &mut self,
        description: &EndpointDescription,
    ) -> Result<Self::PublishSubscribeEndpoints, Self::OpenError> {
        let origin = origin!("RmwZenohAdapter::publish_subscribe");

        let (EndpointName::Topic(topic), EndpointTypes::PublishSubscribe(types)) =
            (&description.settings.name, &description.types)
        else {
            fail!(
                from origin,
                with OpenError::UnsupportedPattern,
                "'{}' is not a publish-subscribe topic", description.settings.name
            );
        };
        let type_name = fail!(
            from origin,
            when TypeName::from_ros(&types.type_name),
            with OpenError::TypeName,
            "'{}' is not a ROS 2 type name", types.type_name
        );

        let qos = description.settings.qos;
        let info = TopicInfo {
            name: topic.clone(),
            type_name: type_name.rmw(),
            type_hash: types.type_hash.clone(),
            qos,
        };
        let key = topic_key(self.node.node.domain_id, &info);
        let congestion_control = match (qos.reliability, qos.history) {
            (Reliability::Reliable, History::KeepAll) => CongestionControl::Block,
            _ => CongestionControl::Drop,
        };
        let reliability = match qos.reliability {
            Reliability::Reliable => zenoh::qos::Reliability::Reliable,
            _ => zenoh::qos::Reliability::BestEffort,
        };

        let mut publisher = self
            .session
            .declare_publisher(key.clone())
            .congestion_control(congestion_control)
            .reliability(reliability)
            .advanced();
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut subscriber = self
            .session
            .declare_subscriber(key)
            .advanced()
            .callback({
                let queue = Arc::clone(&queue);
                let wake = Arc::clone(&self.wake);
                move |sample| {
                    if let Ok(mut queue) = queue.lock() {
                        if qos.history != History::KeepAll && queue.len() >= qos.depth {
                            queue.pop_front();
                        }
                        queue.push_back(sample);
                    }
                    signal(&wake);
                }
            })
            .allowed_origin(Locality::Remote);
        if qos.durability == Durability::TransientLocal {
            publisher = publisher
                .publisher_detection()
                .cache(CacheConfig::default().max_samples(qos.depth));
            subscriber = subscriber
                .subscriber_detection()
                .query_timeout(HISTORY_QUERY_TIMEOUT)
                .history(
                    HistoryConfig::default()
                        .detect_late_publishers()
                        .max_samples(qos.depth),
                );
            if qos.reliability == Reliability::Reliable {
                publisher = publisher.sample_miss_detection(
                    MissDetectionConfig::default().sporadic_heartbeat(SAMPLE_MISS_HEARTBEAT),
                );
                subscriber = subscriber.recovery(RecoveryConfig::default().heartbeat());
            }
        }
        let publisher = fail!(
            from origin,
            when publisher.wait(),
            with OpenError::Publisher,
            "Failed to declare the publisher on topic '{}'", topic
        );
        let subscriber = fail!(
            from origin,
            when subscriber.wait(),
            with OpenError::Subscriber,
            "Failed to declare the subscriber on topic '{}'", topic
        );

        let publisher_token = Token {
            entity_id: self.next_entity_id.to_string(),
            kind: EntityKind::Publisher,
            topic: Some(info.clone()),
            ..self.node.clone()
        };
        self.next_entity_id += 1;
        let subscription_token = Token {
            entity_id: self.next_entity_id.to_string(),
            kind: EntityKind::Subscription,
            topic: Some(info),
            ..self.node.clone()
        };
        self.next_entity_id += 1;
        let gid = Gid::from_token_key(&publisher_token.key());
        let publisher_token = fail!(
            from origin,
            when self.session.liveliness().declare_token(publisher_token.key()).wait(),
            with OpenError::Token,
            "Failed to declare the liveliness token of the publisher on topic '{}'", topic
        );
        let subscription_token = fail!(
            from origin,
            when self.session.liveliness().declare_token(subscription_token.key()).wait(),
            with OpenError::Token,
            "Failed to declare the liveliness token of the subscription on topic '{}'", topic
        );

        Ok(endpoints::PublishSubscribeEndpoints::new(
            publisher,
            subscriber,
            queue,
            gid,
            publisher_token,
            subscription_token,
        ))
    }

    fn request_response(
        &mut self,
        description: &EndpointDescription,
    ) -> Result<Self::RequestResponseEndpoints, Self::OpenError> {
        let origin = origin!("RmwZenohAdapter::request_response");

        let (EndpointName::Service(service), EndpointTypes::RequestResponse { request, .. }) =
            (&description.settings.name, &description.types)
        else {
            fail!(
                from origin,
                with OpenError::UnsupportedPattern,
                "'{}' is not a request-response service", description.settings.name
            );
        };
        let Some(type_name) = TypeName::from_ros(&request.type_name)
            .ok()
            .and_then(|type_name| type_name.service())
            .filter(|service| service.request() == request.type_name)
        else {
            fail!(
                from origin,
                with OpenError::TypeName,
                "'{}' is not the request type of a ROS 2 service", request.type_name
            );
        };

        let qos = description.settings.qos;
        let info = TopicInfo {
            name: service.clone(),
            type_name: type_name.rmw(),
            type_hash: request.type_hash.clone(),
            qos,
        };
        let key = topic_key(self.node.node.domain_id, &info);
        let queries = Arc::new(Mutex::new(VecDeque::new()));
        let queryable = fail!(
            from origin,
            when self
                .session
                .declare_queryable(key.clone())
                .complete(true)
                .callback({
                    let queries = Arc::clone(&queries);
                    let wake = Arc::clone(&self.wake);
                    move |query| {
                        let mut oldest = None;
                        if let Ok(mut queries) = queries.lock() {
                            if qos.history != History::KeepAll && queries.len() >= qos.depth {
                                oldest = queries.pop_front();
                            }
                            queries.push_back(query);
                        }
                        drop(oldest);
                        signal(&wake);
                    }
                })
                .wait(),
            with OpenError::Queryable,
            "Failed to declare the queryable on service '{}'", service
        );
        let querier = fail!(
            from origin,
            when self
                .session
                .declare_querier(key)
                .target(QueryTarget::AllComplete)
                .consolidation(ConsolidationMode::None)
                .timeout(SERVICE_QUERY_TIMEOUT)
                .allowed_destination(Locality::Remote)
                .wait(),
            with OpenError::Querier,
            "Failed to declare the querier on service '{}'", service
        );

        let server_token = Token {
            entity_id: self.next_entity_id.to_string(),
            kind: EntityKind::ServiceServer,
            topic: Some(info.clone()),
            ..self.node.clone()
        };
        self.next_entity_id += 1;
        let client_token = Token {
            entity_id: self.next_entity_id.to_string(),
            kind: EntityKind::ServiceClient,
            topic: Some(info),
            ..self.node.clone()
        };
        self.next_entity_id += 1;
        let gid = Gid::from_token_key(&client_token.key());
        let server_token = fail!(
            from origin,
            when self.session.liveliness().declare_token(server_token.key()).wait(),
            with OpenError::Token,
            "Failed to declare the liveliness token of the server on service '{}'", service
        );
        let client_token = fail!(
            from origin,
            when self.session.liveliness().declare_token(client_token.key()).wait(),
            with OpenError::Token,
            "Failed to declare the liveliness token of the client on service '{}'", service
        );

        Ok(endpoints::RequestResponseEndpoints::new(
            [server_token, client_token],
            queryable,
            querier,
            queries,
            Arc::clone(&self.wake),
            gid,
        ))
    }

    fn event(
        &mut self,
        _description: &EndpointDescription,
    ) -> Result<Self::EventEndpoints, Self::OpenError> {
        Err(OpenError::UnsupportedPattern)
    }
}

/// Signals the attached wake, if any. Called from a zenoh thread.
pub(crate) fn signal(wake: &Mutex<Option<WakeHandle>>) {
    if let Ok(wake) = wake.lock()
        && let Some(wake) = wake.as_ref()
    {
        wake.signal();
    }
}

impl Reactive for RmwZenohAdapter {
    fn attach(&mut self, wake: WakeHandle) {
        let origin = origin!("RmwZenohAdapter::attach");

        match self.wake.lock() {
            Ok(mut attached) => *attached = Some(wake),
            Err(_) => warn!(
                from origin,
                "The wake handle mutex is poisoned, the link cannot be woken by the adapter"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN_ID: usize = 7;
    const DOMAIN_ID_VALUE: &str = "7";
    const NO_DOMAIN_ID_VALUE: &str = "x";

    #[test]
    fn only_from_env_takes_a_valid_domain_id_from_the_environment() {
        unsafe { std::env::remove_var(DOMAIN_ID_VARIABLE) };
        assert_eq!(Config::from_env().domain_id, DEFAULT_DOMAIN_ID);

        unsafe { std::env::set_var(DOMAIN_ID_VARIABLE, DOMAIN_ID_VALUE) };
        assert_eq!(Config::from_env().domain_id, DOMAIN_ID);
        assert_eq!(Config::default().domain_id, DEFAULT_DOMAIN_ID);

        unsafe { std::env::set_var(DOMAIN_ID_VARIABLE, NO_DOMAIN_ID_VALUE) };
        assert_eq!(Config::from_env().domain_id, DEFAULT_DOMAIN_ID);

        unsafe { std::env::remove_var(DOMAIN_ID_VARIABLE) };
    }
}
