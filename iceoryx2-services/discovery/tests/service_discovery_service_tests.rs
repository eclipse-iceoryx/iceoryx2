// Copyright (c) 2025 Contributors to the Eclipse Foundation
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

extern crate alloc;

mod service_discovery_service {

    use iceoryx2::prelude::*;
    use iceoryx2::service::static_config::StaticConfig;
    use iceoryx2::testing::generate_service_name;
    use iceoryx2::testing::*;
    use iceoryx2_bb_testing::assert_that;
    use iceoryx2_bb_testing::test_fail;
    use iceoryx2_services_discovery::service_discovery::{
        Config, DiscoveryEvent, Service, service_name,
    };

    #[test]
    fn service_name_is_discovery_services() {
        assert_that!(service_name().as_str(), eq "discovery/services/");
    }

    #[test]
    fn publishes_details_of_added_and_removed_services_when_configured() {
        const NUMBER_OF_SERVICES_ADDED: usize = 5;
        const NUMBER_OF_SERVICES_REMOVED: usize = 3;

        let iceoryx_config = generate_isolated_config();

        // create a service monitoring service
        let discovery_config = Config {
            sync_on_initialization: true,
            publish_events: true,
            max_subscribers: 1,
            max_buffer_size: 10,
            send_notifications: false,
            max_listeners: 1,
            ..Default::default()
        };
        let mut sut = Service::<ipc::Service>::create(&discovery_config, &iceoryx_config).unwrap();

        // subscribe to the monitoring service
        let node = NodeBuilder::new()
            .config(&iceoryx_config)
            .create::<ipc::Service>()
            .unwrap();

        let service = node
            .service_builder(service_name())
            .publish_subscribe::<DiscoveryEvent>()
            .open_or_create()
            .unwrap();
        let subscriber = service.subscriber_builder().create().unwrap();

        // add some services
        let mut services = vec![];
        for _ in 0..NUMBER_OF_SERVICES_ADDED {
            let service_name = generate_service_name();
            let service = node
                .service_builder(&service_name)
                .publish_subscribe::<u64>()
                .create()
                .unwrap();
            services.push(service);
        }
        sut.spin(|_| {}, |_| {}).unwrap();

        // remove some services
        for _ in 0..NUMBER_OF_SERVICES_REMOVED {
            services.pop();
        }
        sut.spin(|_| {}, |_| {}).unwrap();

        let mut num_added = 0;
        let mut num_removed = 0;
        while let Ok(Some(sample)) = subscriber.receive() {
            match sample.payload() {
                // the discovery service's request-response service is created after the initial sync
                DiscoveryEvent::Added(service) if service.name() == service_name() => {}
                DiscoveryEvent::Added(_) => {
                    num_added += 1;
                }
                DiscoveryEvent::Removed(_) => {
                    num_removed += 1;
                }
            }
        }

        assert_that!(num_added, eq NUMBER_OF_SERVICES_ADDED);
        assert_that!(num_removed, eq NUMBER_OF_SERVICES_REMOVED);
    }

    #[test]
    fn sends_events_for_added_or_removed_services_when_configured() {
        let iceoryx_config = generate_isolated_config();

        // create a service monitoring service
        let discovery_config = Config {
            sync_on_initialization: true,
            publish_events: false,
            max_subscribers: 1,
            send_notifications: true,
            max_listeners: 1,
            ..Default::default()
        };
        let mut sut = Service::<ipc::Service>::create(&discovery_config, &iceoryx_config).unwrap();

        // listen to the monitoring service
        let node = NodeBuilder::new()
            .config(&iceoryx_config)
            .create::<ipc::Service>()
            .unwrap();

        let service = node
            .service_builder(service_name())
            .event()
            .open_or_create()
            .unwrap();
        let listener = service.listener_builder().create().unwrap();

        // add a service
        let service_name = generate_service_name();
        let service = node
            .service_builder(&service_name)
            .publish_subscribe::<u64>()
            .create()
            .unwrap();
        sut.spin(|_| {}, |_| {}).unwrap();

        let number_of_notifications = listener.try_wait(|_| {}).unwrap();
        assert_that!(number_of_notifications, eq 1);

        // remove a service
        drop(service);
        sut.spin(|_| {}, |_| {}).unwrap();

        let number_of_notifications = listener.try_wait(|_| {}).unwrap();
        assert_that!(number_of_notifications, eq 1);
    }

    #[test]
    fn announces_its_own_services() {
        let iceoryx_config = generate_isolated_config();

        // create a service monitoring service
        let discovery_config = Config {
            sync_on_initialization: false,
            publish_events: true,
            max_subscribers: 1,
            send_notifications: false,
            max_listeners: 1,
            ..Default::default()
        };
        let mut sut = Service::<ipc::Service>::create(&discovery_config, &iceoryx_config).unwrap();

        // subscribe to the monitoring service
        let node = NodeBuilder::new()
            .config(&iceoryx_config)
            .create::<ipc::Service>()
            .unwrap();

        let service = node
            .service_builder(service_name())
            .publish_subscribe::<DiscoveryEvent>()
            .open_or_create()
            .unwrap();
        let subscriber = service.subscriber_builder().create().unwrap();

        // check for service changes
        sut.spin(|_| {}, |_| {}).unwrap();

        // verify the addition of the discovery service itself is announced
        let result = subscriber.receive();
        assert_that!(result, is_ok);
        let result = result.unwrap();
        assert_that!(result, is_some);
        let sample = result.unwrap();

        if let DiscoveryEvent::Added(service_info) = sample.payload() {
            assert_that!(service_info.name().to_string(), eq service_name().as_str());
        } else {
            test_fail!("expected DiscoveryEvent::Added for the discovery service")
        }
    }

    #[test]
    fn get_current_discovery_states() -> Result<(), Box<dyn core::error::Error>> {
        const NUM_SERVICES: usize = 100;

        let iceoryx_config = generate_isolated_config();

        // create some services in the main thread
        let node = NodeBuilder::new()
            .config(&iceoryx_config)
            .create::<ipc::Service>()
            .unwrap();

        let service_names: Vec<_> = (0..NUM_SERVICES).map(|_| generate_service_name()).collect();

        let _created_services: Vec<_> = service_names
            .iter()
            .map(|name| {
                node.service_builder(name)
                    .publish_subscribe::<u64>()
                    .create()
                    .unwrap()
            })
            .collect();

        let discovery_config = Config {
            sync_on_initialization: true,
            publish_events: true,
            max_subscribers: 1,
            send_notifications: false,
            max_listeners: 1,
            initial_max_slice_len: NUM_SERVICES,
            ..Default::default()
        };

        let mut sut = Service::<ipc::Service>::create(&discovery_config, &iceoryx_config).unwrap();

        // === Request current discovery state ===
        let service = node
            .service_builder(service_name())
            .request_response::<(), [StaticConfig]>()
            .open_or_create()
            .unwrap();

        let client = service.client_builder().create().unwrap();

        let pending_response = client.loan_uninit()?.write_payload(()).send()?;

        let mut counter = 0;
        let mut discovery_service_counter = 0;

        sut.spin(|_| {}, |_| {})?;

        while let Some(response) = pending_response.receive()? {
            for service in response.payload().iter() {
                if service.name() == service_name() {
                    discovery_service_counter += 1;
                    continue;
                }
                assert_that!(service_names.contains(service.name()), eq true);
                counter += 1;
            }
        }

        assert_that!(counter, eq service_names.len());
        // the publish-subscribe and request-response services of the discovery service
        assert_that!(discovery_service_counter, eq 2);

        Ok(())
    }

    #[test]
    fn cleanup_removes_node_resources() {
        let iceoryx_config = generate_isolated_config();
        let sut = Service::<ipc::Service>::create(&Config::default(), &iceoryx_config).unwrap();

        let mut node_id = None;
        Node::<ipc::Service>::list(&iceoryx_config, |node_state| {
            node_id = Some(*node_state.node_id());
            CallbackProgression::Stop
        })
        .unwrap();
        let node_id = node_id.unwrap();

        assert_that!(iceoryx2::testing::do_stale_node_resources_exist::<ipc::Service>(&iceoryx_config, node_id), eq true);
        drop(sut);
        assert_that!(iceoryx2::testing::do_stale_node_resources_exist::<ipc::Service>(&iceoryx_config, node_id), eq false);
    }
}
