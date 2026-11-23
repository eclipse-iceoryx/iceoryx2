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

use std::sync::{Arc, Mutex};

use iceoryx2_bb_elementary::generation::{Generation, GenerationCounter};
use iceoryx2_link_adapter::{Adapter, EndpointTypes, UnsupportedEndpoints};
use iceoryx2_log::{fail, origin, warn};
use zenoh::liveliness::LivelinessToken;
use zenoh::pubsub::Subscriber;
use zenoh::sample::{Sample, SampleKind};
use zenoh::{Session, Wait};

use crate::codec::{EntityKind, NodeInfo, Token, TypeName, liveliness_subscription_key};
use crate::endpoint_description::{
    EndpointDescription, EndpointName, EndpointSettings, MessageType,
};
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
    graph: Arc<Mutex<Graph>>,
    generation: Arc<GenerationCounter>,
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

        let graph = Arc::new(Mutex::new(Graph::default()));
        let generation = Arc::new(GenerationCounter::new());
        let subscriber = fail!(
            from origin,
            when session
                .liveliness()
                .declare_subscriber(liveliness_subscription_key(config.domain_id))
                .history(true)
                .callback({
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
            graph,
            generation,
            _node_token: node_token,
            _subscriber: subscriber,
            session,
        })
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
    type PublishSubscribeEndpoints = UnsupportedEndpoints;
    type RequestResponseEndpoints = UnsupportedEndpoints;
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
            let ros_type_name = type_name.ros();
            if INTERNAL_SERVICE_TYPES
                .iter()
                .any(|prefix| ros_type_name.starts_with(prefix))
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
                        type_name: type_name.request(),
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
        _description: &EndpointDescription,
    ) -> Result<Self::PublishSubscribeEndpoints, Self::OpenError> {
        Err(OpenError::UnsupportedPattern)
    }

    fn request_response(
        &mut self,
        _description: &EndpointDescription,
    ) -> Result<Self::RequestResponseEndpoints, Self::OpenError> {
        Err(OpenError::UnsupportedPattern)
    }

    fn event(
        &mut self,
        _description: &EndpointDescription,
    ) -> Result<Self::EventEndpoints, Self::OpenError> {
        Err(OpenError::UnsupportedPattern)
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
