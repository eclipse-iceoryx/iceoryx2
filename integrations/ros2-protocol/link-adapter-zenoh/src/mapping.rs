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

use core::convert::Infallible;

use iceoryx2::service::service_name::ServiceName;
use iceoryx2_link_adapter::Mapping;
use iceoryx2_link_backend::AllowList;
use iceoryx2_link_backend::service_description::{
    Identified, PatternSettings, PublishSubscribeSettings, ServiceSettings,
};
use iceoryx2_log::{origin, warn};

use crate::codec::{Durability, History, QosProfile, Reliability};
use crate::endpoint_description::{EndpointName, EndpointSettings};

const TOPIC_PREFIX: &str = "ros2://topics";
const NAME_SEPARATOR: char = '/';

/// Maps services named after a ROS 2 topic to that topic.
///
/// A service named `ros2://topics/<topic>` maps to the topic `/<topic>`
/// and back, for the topics the provided [`AllowList`] admits. Settings the
/// QoS profile does not provide take the defaults of the iceoryx2
/// configuration the mapping is created with.
#[derive(Debug, Default, Clone)]
pub struct PrefixMapping {
    allowlist: AllowList,
    config: iceoryx2::config::Config,
}

impl PrefixMapping {
    pub fn new(allowlist: AllowList, config: iceoryx2::config::Config) -> Self {
        Self { allowlist, config }
    }
}

impl Mapping for PrefixMapping {
    type EndpointSettings = EndpointSettings;
    type Error = Infallible;

    fn local(&self, remote: &EndpointSettings) -> Result<Option<ServiceSettings>, Self::Error> {
        let origin = origin!("PrefixMapping::local");

        let EndpointName::Topic(topic) = &remote.name else {
            return Ok(None);
        };
        if !self.allowlist.admits(topic) {
            return Ok(None);
        }

        let service_name = match ServiceName::new(&format!("{TOPIC_PREFIX}{topic}")) {
            Ok(service_name) => service_name,
            Err(error) => {
                warn!(
                    from origin,
                    "'{}' cannot be mapped to a valid iceoryx2 service name and is not covered: {}",
                    topic, error
                );
                return Ok(None);
            }
        };

        let defaults = &self.config.defaults.publish_subscribe;
        let qos = remote.qos;
        let depth = match qos.history {
            History::KeepLast => qos.depth,
            _ => defaults.subscriber_max_buffer_size,
        };
        let settings = PublishSubscribeSettings {
            max_subscribers: defaults.max_subscribers,
            max_publishers: defaults.max_publishers,
            max_nodes: defaults.max_nodes,
            history_size: match qos.durability {
                Durability::TransientLocal => depth,
                _ => defaults.publisher_history_size,
            },
            subscriber_max_buffer_size: depth,
            subscriber_max_borrowed_samples: defaults.subscriber_max_borrowed_samples,
            safe_overflow: qos.history != History::KeepAll,
        };

        Ok(Some(ServiceSettings::new(
            service_name,
            PatternSettings::PublishSubscribe(settings),
        )))
    }

    fn remote(&self, local: &ServiceSettings) -> Result<Option<EndpointSettings>, Self::Error> {
        let PatternSettings::PublishSubscribe(settings) = &local.pattern else {
            return Ok(None);
        };
        let service_name = local.id();
        let Some(topic) = service_name
            .as_str()
            .strip_prefix(TOPIC_PREFIX)
            .filter(|topic| topic.starts_with(NAME_SEPARATOR))
        else {
            return Ok(None);
        };
        if !self.allowlist.admits(topic) {
            return Ok(None);
        }

        Ok(Some(EndpointSettings {
            name: EndpointName::Topic(topic.to_string()),
            qos: QosProfile {
                reliability: Reliability::Reliable,
                durability: match settings.history_size {
                    0 => Durability::Volatile,
                    _ => Durability::TransientLocal,
                },
                history: match settings.safe_overflow {
                    true => History::KeepLast,
                    false => History::KeepAll,
                },
                depth: settings
                    .subscriber_max_buffer_size
                    .max(settings.history_size),
                ..QosProfile::default()
            },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iceoryx2_bb_testing::assert_that;

    const TOPIC: &str = "/robot/chatter";
    const SERVICE: &str = "ros2://topics/robot/chatter";
    const OTHER_SERVICE: &str = "robot/chatter";
    const ALLOWED: &str = "/robot/*";
    const DEPTH: usize = 7;

    fn settings(history_size: usize, safe_overflow: bool) -> ServiceSettings {
        ServiceSettings::new(
            ServiceName::new(SERVICE).expect("a valid service name"),
            PatternSettings::PublishSubscribe(PublishSubscribeSettings {
                history_size,
                subscriber_max_buffer_size: DEPTH,
                safe_overflow,
                ..PublishSubscribeSettings::from_config(&iceoryx2::config::Config::default())
            }),
        )
    }

    fn topic(qos: QosProfile) -> EndpointSettings {
        EndpointSettings {
            name: EndpointName::Topic(TOPIC.to_string()),
            qos,
        }
    }

    #[test]
    fn a_topic_and_its_service_map_to_each_other() {
        let sut = PrefixMapping::new(AllowList::all(), iceoryx2::config::Config::default());

        let local = sut
            .local(&topic(QosProfile::default()))
            .expect("infallible");
        let remote = sut.remote(&settings(0, true)).expect("infallible");

        assert_that!(local.map(|local| local.id().as_str().to_string()), eq Some(SERVICE.to_string()));
        assert_that!(remote.map(|remote| remote.name), eq Some(EndpointName::Topic(TOPIC.to_string())));
    }

    #[test]
    fn a_service_without_the_prefix_is_not_covered() {
        let sut = PrefixMapping::new(AllowList::all(), iceoryx2::config::Config::default());
        let local = ServiceSettings::new(
            ServiceName::new(OTHER_SERVICE).expect("a valid service name"),
            settings(0, true).pattern,
        );

        assert_that!(sut.remote(&local), eq Ok(None));
    }

    #[test]
    fn topics_the_allow_list_refuses_are_not_covered() {
        let sut = PrefixMapping::new(
            AllowList::new(&["/other/*"]),
            iceoryx2::config::Config::default(),
        );

        assert_that!(sut.local(&topic(QosProfile::default())), eq Ok(None));
        assert_that!(sut.remote(&settings(0, true)), eq Ok(None));
    }

    #[test]
    fn transient_local_keep_all_and_history_settings_map_to_each_other() {
        let sut = PrefixMapping::new(
            AllowList::new(&[ALLOWED]),
            iceoryx2::config::Config::default(),
        );
        let qos = QosProfile {
            durability: Durability::TransientLocal,
            history: History::KeepAll,
            depth: DEPTH,
            ..QosProfile::default()
        };

        let remote = sut.remote(&settings(DEPTH, false)).expect("infallible");
        let local = sut.local(&topic(qos)).expect("infallible");

        assert_that!(remote, eq Some(topic(qos)));
        let Some(PatternSettings::PublishSubscribe(local)) = local.map(|local| local.pattern)
        else {
            panic!("the topic maps to a publish-subscribe service");
        };
        assert_that!(local.safe_overflow, eq false);
        assert_that!(local.history_size, eq local.subscriber_max_buffer_size);
    }
}
