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

//! The ROS 2 graph as the liveliness tokens of `rmw_zenoh_cpp` announce it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::codec::{EntityKind, Token, TopicInfo};

#[derive(Debug, Default, Clone)]
pub(crate) struct Graph {
    entities: Arc<BTreeMap<String, Token>>,
}

/// The entities on one topic or service name.
pub(crate) struct Endpoint<'a> {
    pub(crate) info: &'a TopicInfo,
    pub(crate) types: BTreeSet<(&'a str, &'a str)>,
    from_provider: bool,
}

pub(crate) type Listing<'a> = BTreeMap<&'a str, Endpoint<'a>>;

impl Graph {
    /// Adds the entity of a token, true when the graph changed.
    pub(crate) fn put(&mut self, key: &str, token: Token) -> bool {
        Arc::make_mut(&mut self.entities)
            .insert(key.to_string(), token)
            .is_none()
    }

    /// Removes the entity of a token, true when the graph changed.
    pub(crate) fn delete(&mut self, key: &str) -> bool {
        Arc::make_mut(&mut self.entities).remove(key).is_some()
    }

    /// The topics and the services of the entities whose token passes `filter`.
    pub(crate) fn endpoints(&self, filter: impl Fn(&Token) -> bool) -> (Listing<'_>, Listing<'_>) {
        let mut topics = Listing::new();
        let mut services = Listing::new();
        for token in self.entities.values().filter(|token| filter(token)) {
            let (listing, from_provider) = match token.kind {
                EntityKind::Node => continue,
                EntityKind::Publisher => (&mut topics, true),
                EntityKind::Subscription => (&mut topics, false),
                EntityKind::ServiceServer => (&mut services, true),
                EntityKind::ServiceClient => (&mut services, false),
            };
            let Some(topic) = &token.topic else {
                continue;
            };
            let endpoint = listing
                .entry(topic.name.as_str())
                .or_insert_with(|| Endpoint {
                    info: topic,
                    types: BTreeSet::new(),
                    from_provider,
                });
            if from_provider && !endpoint.from_provider {
                endpoint.info = topic;
                endpoint.from_provider = true;
            }
            endpoint
                .types
                .insert((topic.type_name.as_str(), topic.type_hash.as_str()));
        }
        (topics, services)
    }

    pub(crate) fn type_hash(&self, type_name: &str) -> Option<&str> {
        self.entities
            .values()
            .filter_map(|token| token.topic.as_ref())
            .find(|topic| topic.type_name == type_name)
            .map(|topic| topic.type_hash.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZID: &str = "6eeb7dddf6026d46786c8f11706568af";
    const OTHER_ZID: &str = "14cad03f5fb80bfe4d25373a53747a71";
    const PUBLISHER: &str = "MP";
    const SUBSCRIPTION: &str = "MS";
    const SERVICE_SERVER: &str = "SS";
    const SERVICE_CLIENT: &str = "SC";
    const CHATTER: &str = "/chatter";
    const OTHER_TOPIC: &str = "/status";
    const ADD_TWO_INTS: &str = "/add_two_ints";
    const OTHER_SERVICE: &str = "/reset";
    const STRING_TYPE: &str = "std_msgs::msg::dds_::String_";
    const INT32_TYPE: &str = "std_msgs::msg::dds_::Int32_";
    const TYPE_HASH: &str =
        "RIHS01_df668c740482bbd48fb39d76a70dfd4bd59db1288021743503259e948f6b1a18";
    const NODE: &str = "@ros2_lv/0/6eeb7dddf6026d46786c8f11706568af/0/0/NN/%/%/talker";
    const FIRST_DEPTH: usize = 7;
    const SECOND_DEPTH: usize = 8;
    const THIRD_DEPTH: usize = 9;
    const FOURTH_DEPTH: usize = 10;

    fn typed_key(zid: &str, kind: &str, name: &str, type_name: &str, depth: usize) -> String {
        format!(
            "@ros2_lv/0/{zid}/0/11/{kind}/%/%/talker/{}/{type_name}/{TYPE_HASH}/::,{depth}:,:,:,,",
            name.replace('/', "%")
        )
    }

    fn key(zid: &str, kind: &str, name: &str, depth: usize) -> String {
        typed_key(zid, kind, name, STRING_TYPE, depth)
    }

    fn put(graph: &mut Graph, key: &str) -> bool {
        graph.put(key, Token::parse(key).expect("the key parses"))
    }

    fn depths<'a>(listing: &Listing<'a>) -> BTreeMap<&'a str, usize> {
        listing
            .iter()
            .map(|(name, endpoint)| (*name, endpoint.info.qos.depth))
            .collect()
    }

    fn listed<'a>(entries: &[(&'a str, usize)]) -> BTreeMap<&'a str, usize> {
        entries.iter().copied().collect()
    }

    #[test]
    fn put_of_a_new_token_changes_the_graph() {
        let mut graph = Graph::default();

        assert!(put(&mut graph, &key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH)));
        let (topics, _) = graph.endpoints(|_| true);
        assert_eq!(depths(&topics), listed(&[(CHATTER, FIRST_DEPTH)]));
    }

    #[test]
    fn repeated_put_does_not_change_the_graph() {
        let mut graph = Graph::default();
        let publisher = key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH);

        assert!(put(&mut graph, &publisher));
        assert!(!put(&mut graph, &publisher));
        let (topics, _) = graph.endpoints(|_| true);
        assert_eq!(depths(&topics), listed(&[(CHATTER, FIRST_DEPTH)]));
    }

    #[test]
    fn delete_of_a_known_token_changes_the_graph() {
        let mut graph = Graph::default();
        let publisher = key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH);

        assert!(put(&mut graph, &publisher));
        assert!(put(
            &mut graph,
            &key(ZID, PUBLISHER, OTHER_TOPIC, SECOND_DEPTH)
        ));
        assert!(graph.delete(&publisher));
        let (topics, _) = graph.endpoints(|_| true);
        assert_eq!(depths(&topics), listed(&[(OTHER_TOPIC, SECOND_DEPTH)]));
    }

    #[test]
    fn delete_of_an_unknown_token_does_not_change_the_graph() {
        let mut graph = Graph::default();
        let publisher = key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH);

        assert!(put(&mut graph, &publisher));
        assert!(graph.delete(&publisher));
        assert!(!graph.delete(&publisher));
    }

    #[test]
    fn clone_keeps_its_entities_when_the_original_changes() {
        let mut graph = Graph::default();
        let publisher = key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH);

        assert!(put(&mut graph, &publisher));
        let snapshot = graph.clone();
        assert!(graph.delete(&publisher));
        assert!(put(
            &mut graph,
            &key(ZID, PUBLISHER, OTHER_TOPIC, SECOND_DEPTH)
        ));

        let (topics, _) = snapshot.endpoints(|_| true);
        assert_eq!(depths(&topics), listed(&[(CHATTER, FIRST_DEPTH)]));
        let (topics, _) = graph.endpoints(|_| true);
        assert_eq!(depths(&topics), listed(&[(OTHER_TOPIC, SECOND_DEPTH)]));
    }

    #[test]
    fn node_token_is_in_neither_listing() {
        let mut graph = Graph::default();

        assert!(put(&mut graph, NODE));
        let (topics, services) = graph.endpoints(|_| true);
        assert_eq!(depths(&topics), listed(&[]));
        assert_eq!(depths(&services), listed(&[]));
    }

    #[test]
    fn topics_and_services_are_split_by_kind() {
        let mut graph = Graph::default();

        for token in [
            key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH),
            key(ZID, SUBSCRIPTION, OTHER_TOPIC, SECOND_DEPTH),
            key(ZID, SERVICE_SERVER, ADD_TWO_INTS, THIRD_DEPTH),
            key(ZID, SERVICE_CLIENT, OTHER_SERVICE, FOURTH_DEPTH),
        ] {
            assert!(put(&mut graph, &token));
        }

        let (topics, services) = graph.endpoints(|_| true);
        assert_eq!(
            depths(&topics),
            listed(&[(CHATTER, FIRST_DEPTH), (OTHER_TOPIC, SECOND_DEPTH)])
        );
        assert_eq!(
            depths(&services),
            listed(&[(ADD_TWO_INTS, THIRD_DEPTH), (OTHER_SERVICE, FOURTH_DEPTH)])
        );
    }

    #[test]
    fn filter_hides_only_the_rejected_entities() {
        let mut graph = Graph::default();

        for token in [
            key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH),
            key(OTHER_ZID, PUBLISHER, CHATTER, SECOND_DEPTH),
            key(ZID, SERVICE_SERVER, ADD_TWO_INTS, THIRD_DEPTH),
            key(OTHER_ZID, SERVICE_SERVER, ADD_TWO_INTS, FOURTH_DEPTH),
        ] {
            assert!(put(&mut graph, &token));
        }

        let (topics, services) = graph.endpoints(|token| token.zid != ZID);
        assert_eq!(depths(&topics), listed(&[(CHATTER, SECOND_DEPTH)]));
        assert_eq!(depths(&services), listed(&[(ADD_TWO_INTS, FOURTH_DEPTH)]));
    }

    #[test]
    fn topic_takes_the_first_publisher_in_key_order() {
        let mut graph = Graph::default();

        for token in [
            key(ZID, PUBLISHER, CHATTER, THIRD_DEPTH),
            key(OTHER_ZID, SUBSCRIPTION, CHATTER, FIRST_DEPTH),
            key(ZID, PUBLISHER, CHATTER, SECOND_DEPTH),
            key(ZID, SUBSCRIPTION, OTHER_TOPIC, THIRD_DEPTH),
            key(OTHER_ZID, SUBSCRIPTION, OTHER_TOPIC, FOURTH_DEPTH),
        ] {
            assert!(put(&mut graph, &token));
        }

        let (topics, _) = graph.endpoints(|_| true);
        assert_eq!(
            depths(&topics),
            listed(&[(CHATTER, SECOND_DEPTH), (OTHER_TOPIC, FOURTH_DEPTH)])
        );
    }

    #[test]
    fn service_takes_the_first_server_in_key_order() {
        let mut graph = Graph::default();

        for token in [
            key(ZID, SERVICE_SERVER, ADD_TWO_INTS, THIRD_DEPTH),
            key(OTHER_ZID, SERVICE_CLIENT, ADD_TWO_INTS, FIRST_DEPTH),
            key(ZID, SERVICE_SERVER, ADD_TWO_INTS, SECOND_DEPTH),
            key(ZID, SERVICE_CLIENT, OTHER_SERVICE, THIRD_DEPTH),
            key(OTHER_ZID, SERVICE_CLIENT, OTHER_SERVICE, FOURTH_DEPTH),
        ] {
            assert!(put(&mut graph, &token));
        }

        let (_, services) = graph.endpoints(|_| true);
        assert_eq!(
            depths(&services),
            listed(&[(ADD_TWO_INTS, SECOND_DEPTH), (OTHER_SERVICE, FOURTH_DEPTH)])
        );
    }

    #[test]
    fn endpoint_collects_every_distinct_type() {
        let mut graph = Graph::default();

        for token in [
            key(ZID, PUBLISHER, CHATTER, FIRST_DEPTH),
            key(ZID, SUBSCRIPTION, CHATTER, SECOND_DEPTH),
            typed_key(OTHER_ZID, SUBSCRIPTION, CHATTER, INT32_TYPE, THIRD_DEPTH),
            key(ZID, SERVICE_SERVER, ADD_TWO_INTS, FOURTH_DEPTH),
        ] {
            assert!(put(&mut graph, &token));
        }

        let (topics, services) = graph.endpoints(|_| true);
        assert_eq!(
            topics[CHATTER].types,
            BTreeSet::from([(STRING_TYPE, TYPE_HASH), (INT32_TYPE, TYPE_HASH)])
        );
        assert_eq!(
            services[ADD_TWO_INTS].types,
            BTreeSet::from([(STRING_TYPE, TYPE_HASH)])
        );
    }
}
