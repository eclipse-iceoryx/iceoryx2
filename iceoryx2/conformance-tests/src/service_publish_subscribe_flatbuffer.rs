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

extern crate alloc;

use iceoryx2_bb_testing_macros::conformance_tests;

#[allow(clippy::module_inception)]
#[conformance_tests]
pub mod service_publish_subscribe_flatbuffer {
    use alloc::vec;
    use flatbuffers::{FlatBufferBuilder, WIPOffset};
    use iceoryx2::sample_mut_uninit::FlatbufferMemory;
    use iceoryx2::service::builder::FlatbufferSchemaCompatibilityCheck;
    use iceoryx2::service::builder::publish_subscribe::{
        PublishSubscribeCreateError, PublishSubscribeOpenError,
    };
    use iceoryx2::service::marker::{CustomHeaderMarker, CustomPayloadMarker};
    use iceoryx2::service::messaging_pattern::MessagingPattern;
    use iceoryx2::service::port_factory::PortFactory;
    use iceoryx2::service::static_config::message_type_details::{TypeDetail, TypeVariant};
    use iceoryx2::service::{__internal_payload_type_definition, Service, marker::Flatbuffer};
    use iceoryx2_bb_container::string::String as _;
    use iceoryx2_bb_elementary::allocation_strategy::AllocationStrategy;
    use iceoryx2_bb_flatbuffers_generated_support_files::binding::testing::{
        Entry, EntryArgs, UnboundedData, UnboundedDataArgs, root_as_unbounded_data,
    };
    use iceoryx2_bb_flatbuffers_generated_support_files::schema::testing as schema;
    use iceoryx2_bb_posix::config::TEST_DIRECTORY;
    use iceoryx2_bb_posix::testing::*;
    use iceoryx2_bb_testing::assert_that;
    use iceoryx2_bb_testing_macros::conformance_test;
    use iceoryx2_cal::static_storage::StaticStorageView;
    use iceoryx2_testing::*;

    #[conformance_test]
    pub fn create_fails_when_no_schema_file_is_available<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .create();

        assert_that!(sut.err(), eq Some(PublishSubscribeCreateError::UnableToAcquireTypeDefinition));
    }

    #[conformance_test]
    pub fn create_succeeds_with_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn create_fails_when_wrong_suffix_is_used_in_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(&"some_definition.fbs".try_into().unwrap())
            .create();

        assert_that!(sut.err(), eq Some(PublishSubscribeCreateError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_no_schema_file_is_available<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .open();

        assert_that!(sut.err(), eq Some(PublishSubscribeOpenError::UnableToAcquireTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_wrong_suffix_is_used_in_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(&"some_definition.fbs".try_into().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(PublishSubscribeOpenError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_schema_is_not_the_same<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA_ALT, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(PublishSubscribeOpenError::IncompatibleTypes));
    }

    #[conformance_test]
    pub fn open_succeeds_when_schema_content_is_identical<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .open();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn open_succeeds_when_schema_content_differs_but_root_type_matches<
        Sut: Service + 'static,
    >() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let schema_file_alt = create_typed_file_with_bytes(schema::UNBOUNDED_DATA_ALT, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let sut = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<Flatbuffer<UnboundedData>>()
                .flatbuffer_schema_path(schema_file_alt.path().unwrap())
                .flatbuffer_schema_compatibility_check(FlatbufferSchemaCompatibilityCheck::RootType)
                .open()
                .unwrap()
        };

        let type_definition = sut.type_definition().unwrap();
        assert_that!(type_definition.len(), eq schema::UNBOUNDED_DATA.len() as u64);
        let mut buffer = vec![0u8; type_definition.len() as usize];
        type_definition.read(&mut buffer).unwrap();

        assert_that!(schema::UNBOUNDED_DATA, eq buffer.as_slice());
    }

    #[conformance_test]
    pub fn schema_path_lookup_works_when_creating_a_service<Sut: Service>() {
        let mut test = Test::<Sut>::new();
        test.config_mut().global.service.flatbuffer_schema_path = Some(TEST_DIRECTORY);
        let node = test.create_node();
        let service_name = generate_service_name();
        let _schema_file = create_file_with_bytes_at(schema::UNBOUNDED_DATA, "unbounded_data.bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .create();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn schema_path_lookup_works_when_opening_a_service<Sut: Service>() {
        let mut test = Test::<Sut>::new();
        test.config_mut().global.service.flatbuffer_schema_path = Some(TEST_DIRECTORY);
        let node = test.create_node();
        let service_name = generate_service_name();
        let _schema_file = create_file_with_bytes_at(schema::UNBOUNDED_DATA, "unbounded_data.bfbs");

        let _sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .create()
            .unwrap();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .open();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn payload_type_definition_is_read_from_the_static_config<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let _service = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();
        let details = Sut::details(
            &service_name,
            test.config(),
            MessagingPattern::PublishSubscribe,
        )
        .unwrap()
        .unwrap();

        let sut = __internal_payload_type_definition::<Sut>(test.config(), &details.static_details);

        assert_that!(sut, eq Ok(Some(schema::UNBOUNDED_DATA.to_vec())));
    }

    #[conformance_test]
    pub fn a_payload_without_type_definition_has_none<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let _service = node
            .service_builder(&service_name)
            .publish_subscribe::<u64>()
            .create()
            .unwrap();
        let details = Sut::details(
            &service_name,
            test.config(),
            MessagingPattern::PublishSubscribe,
        )
        .unwrap()
        .unwrap();

        let sut = __internal_payload_type_definition::<Sut>(test.config(), &details.static_details);

        assert_that!(sut, eq Ok(None));
    }

    #[conformance_test]
    pub fn service_schema_is_identical_to_origin<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let type_definition = sut.type_definition().unwrap();

        assert_that!(type_definition.len(), eq schema::UNBOUNDED_DATA.len() as u64);
        let mut buffer = vec![0u8; type_definition.len() as usize];
        type_definition.read(&mut buffer).unwrap();

        assert_that!(schema::UNBOUNDED_DATA, eq buffer.as_slice());
    }

    fn produce_example_data<'a, Sut: Service + 'static>(
        builder: &mut FlatBufferBuilder<'static, FlatbufferMemory<Sut>>,
        title: &str,
        data_1: i32,
        data_2: u64,
        number_of_entries: usize,
    ) -> WIPOffset<UnboundedData<'a>> {
        let title = builder.create_string(title);
        let mut entries = vec![];

        for _ in 0..number_of_entries {
            entries.push(Entry::create(builder, &EntryArgs { data_1, data_2 }));
        }
        let entries = builder.create_vector(&entries);
        UnboundedData::create(
            builder,
            &UnboundedDataArgs {
                title: Some(title),
                entries: Some(entries),
            },
        )
    }

    #[conformance_test]
    pub fn publish_subscribe_works<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();
        let subscriber = sut.subscriber_builder().create().unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data =
            produce_example_data(builder, "schorschi marked nalas territory", 123, 456, 1);
        sample.assume_init(unbounded_data).send().unwrap();

        let sample = subscriber.receive().unwrap().unwrap();
        let unbounded_data = sample.payload_root().unwrap();

        assert_that!(unbounded_data.title(), eq Some("schorschi marked nalas territory"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 1);
        assert_that!(unbounded_data.entries().unwrap().get(0).data_1(), eq 123);
        assert_that!(unbounded_data.entries().unwrap().get(0).data_2(), eq 456);
    }

    fn publisher_allocates_more_memory_when_initial_reserve_is_out<Sut: Service + 'static>(
        allocation_strategy: AllocationStrategy,
    ) {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(allocation_strategy)
            .create()
            .unwrap();
        let subscriber = sut.subscriber_builder().create().unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data =
            produce_example_data(builder, "go away, nothing to sniff here", 78, 9, 50);
        sample.assume_init(unbounded_data).send().unwrap();

        let sample = subscriber.receive().unwrap().unwrap();
        let unbounded_data = sample.payload_root().unwrap();

        assert_that!(unbounded_data.title(), eq Some("go away, nothing to sniff here"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 50);
        for n in 0..50 {
            assert_that!(unbounded_data.entries().unwrap().get(n).data_1(), eq 78);
            assert_that!(unbounded_data.entries().unwrap().get(n).data_2(), eq 9);
        }
    }

    #[conformance_test]
    pub fn publisher_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_power_of_two<
        Sut: Service + 'static,
    >() {
        publisher_allocates_more_memory_when_initial_reserve_is_out::<Sut>(
            AllocationStrategy::PowerOfTwo,
        );
    }

    #[conformance_test]
    pub fn publisher_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_best_fit<
        Sut: Service + 'static,
    >() {
        publisher_allocates_more_memory_when_initial_reserve_is_out::<Sut>(
            AllocationStrategy::BestFit,
        );
    }

    #[should_panic]
    #[conformance_test]
    pub fn publisher_does_not_allocate_when_allocation_strategy_is_static<
        Sut: Service + 'static,
    >() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(AllocationStrategy::Static)
            .create()
            .unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();

        // panics here. flatbuffer handles out-of-memory from the allocator always with a panic and
        // does not support any clean error handling
        let _title = builder.create_string("oh no more memory");
    }

    #[conformance_test]
    pub fn data_can_be_reconstructed_from_payload_bytes<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();
        let subscriber = sut.subscriber_builder().create().unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data =
            produce_example_data(builder, "there is a butterfly on nalas nose", 44, 55, 1);
        sample.assume_init(unbounded_data).send().unwrap();

        let sample = subscriber.receive().unwrap().unwrap();
        let unbounded_data = root_as_unbounded_data(sample.payload_bytes()).unwrap();

        assert_that!(unbounded_data.title(), eq Some("there is a butterfly on nalas nose"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 1);
        for n in 0..1 {
            assert_that!(unbounded_data.entries().unwrap().get(n).data_1(), eq 44);
            assert_that!(unbounded_data.entries().unwrap().get(n).data_2(), eq 55);
        }
    }

    #[conformance_test]
    pub fn publisher_can_read_its_own_serialized_data<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data = produce_example_data(builder, "ouh bailey", 123, 221, 10);
        let sample = sample.assume_init(unbounded_data);

        let unbounded_data = root_as_unbounded_data(sample.payload_bytes()).unwrap();

        assert_that!(unbounded_data.title(), eq Some("ouh bailey"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 10);
        for n in 0..10 {
            assert_that!(unbounded_data.entries().unwrap().get(n).data_1(), eq 123);
            assert_that!(unbounded_data.entries().unwrap().get(n).data_2(), eq 221);
        }
    }

    #[conformance_test]
    pub fn publish_subscribe_with_user_header_works<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .user_header::<u128>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();
        let subscriber = sut.subscriber_builder().create().unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data = produce_example_data(builder, "nala rocket", 123, 456, 1);
        let mut sample = sample.assume_init(unbounded_data);
        *sample.user_header_mut() = 44564;
        sample.send().unwrap();

        let sample = subscriber.receive().unwrap().unwrap();
        let unbounded_data = sample.payload_root().unwrap();

        assert_that!(*sample.user_header(), eq 44564);
        assert_that!(unbounded_data.title(), eq Some("nala rocket"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 1);
        assert_that!(unbounded_data.entries().unwrap().get(0).data_1(), eq 123);
        assert_that!(unbounded_data.entries().unwrap().get(0).data_2(), eq 456);
    }

    fn user_header_and_dynamic_reallocation_works<Sut: Service + 'static>(
        allocation_strategy: AllocationStrategy,
    ) {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .user_header::<u128>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(allocation_strategy)
            .create()
            .unwrap();
        let subscriber = sut.subscriber_builder().create().unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data =
            produce_example_data(builder, "zoom zoom goes the coyote", 321, 991, 50);
        let mut sample = sample.assume_init(unbounded_data);
        *sample.user_header_mut() = 9191919;
        sample.send().unwrap();

        let sample = subscriber.receive().unwrap().unwrap();
        let unbounded_data = sample.payload_root().unwrap();

        assert_that!(*sample.user_header(), eq 9191919);
        assert_that!(unbounded_data.title(), eq Some("zoom zoom goes the coyote"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 50);
        for i in 0..50 {
            assert_that!(unbounded_data.entries().unwrap().get(i).data_1(), eq 321);
            assert_that!(unbounded_data.entries().unwrap().get(i).data_2(), eq 991);
        }
    }

    #[conformance_test]
    pub fn user_header_and_dynamic_reallocation_works_with_allocation_strategy_power_of_two<
        Sut: Service + 'static,
    >() {
        user_header_and_dynamic_reallocation_works::<Sut>(AllocationStrategy::PowerOfTwo);
    }

    #[conformance_test]
    pub fn user_header_and_dynamic_reallocation_works_with_allocation_strategy_best_fit<
        Sut: Service + 'static,
    >() {
        user_header_and_dynamic_reallocation_works::<Sut>(AllocationStrategy::BestFit);
    }

    #[conformance_test]
    pub fn the_serialized_bytes_are_identical_on_publisher_and_subscriber_side<
        Sut: Service + 'static,
    >() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let publisher = sut
            .publisher_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(AllocationStrategy::PowerOfTwo)
            .create()
            .unwrap();
        let subscriber = sut.subscriber_builder().create().unwrap();

        let mut sample = publisher.loan_flatbuffer().unwrap();
        let builder = sample.flatbuffer_builder();
        let unbounded_data = produce_example_data(builder, "dusty doggy", 9102, 641728, 50);
        let sample = sample.assume_init(unbounded_data);
        let bytes = sample.payload_bytes().to_vec();
        sample.send().unwrap();

        let sample = subscriber.receive().unwrap().unwrap();
        assert_that!(sample.payload_bytes(), eq & bytes);
    }

    #[conformance_test]
    pub fn custom_payload_grows_to_the_bytes_of_a_flatbuffer<Sut: Service + 'static>() {
        const BYTES: &[u8] = b"a serialized flatbuffer";

        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let typed = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();
        let subscriber = typed.subscriber_builder().create().unwrap();

        let untyped = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .user_header::<CustomHeaderMarker>()
                .__internal_set_user_header_type_details(&TypeDetail::new::<()>(
                    TypeVariant::FixedSize,
                ))
                .__internal_set_payload_type_details(&flatbuffer_type_detail())
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .open()
                .unwrap()
        };
        let publisher = untyped
            .publisher_builder()
            .allocation_strategy(AllocationStrategy::PowerOfTwo)
            .create()
            .unwrap();

        // A flatbuffer is loaned as one element, which is too small for the
        // bytes.
        let mut sample = unsafe { publisher.loan_custom_payload(1).unwrap() };

        // The memory of the sample is grown until the bytes fit.
        let mut memory = sample.__internal_create_resizable_memory();
        memory.grow_downwards_with_size(BYTES.len(), 0).unwrap();

        // The bytes are written at the end of the memory, where a flatbuffer
        // builder leaves its finished buffer.
        let start = memory.len() - BYTES.len();
        memory[start..].copy_from_slice(BYTES);

        // The sample is told where its payload starts. This records the
        // payload offset and the payload length in the header.
        sample.__internal_finish_serialized(memory[start..].as_ptr());
        unsafe { sample.assume_init().send().unwrap() };

        // The subscriber sees exactly the bytes, with nothing after them.
        let sample = subscriber.receive().unwrap().unwrap();
        assert_that!(sample.payload_bytes(), eq BYTES);
    }

    #[conformance_test]
    pub fn create_records_the_root_type_of_the_schema<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let payload = &sut.static_config().message_type_details().payload;
        assert_that!(payload.type_name().as_str(), eq "iox2::Flatbuffer<Testing.UnboundedData>");
    }

    #[conformance_test]
    pub fn create_with_schema_bytes_records_the_root_type_of_the_schema<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();

        let sut = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .__internal_set_payload_type_details(&flatbuffer_type_detail())
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .create()
                .unwrap()
        };

        let payload = &sut.static_config().message_type_details().payload;
        assert_that!(payload.type_name().as_str(), eq "iox2::Flatbuffer<Testing.UnboundedData>");
    }

    #[conformance_test]
    pub fn create_fails_when_schema_declares_no_root_type<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::NO_ROOT_TYPE, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        assert_that!(
            sut.err(),
            eq Some(PublishSubscribeCreateError::TypeDefinitionHasNoRootType)
        );
    }

    #[conformance_test]
    pub fn open_fails_when_schema_declares_no_root_type<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let no_root_type_schema_file = create_typed_file_with_bytes(schema::NO_ROOT_TYPE, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(no_root_type_schema_file.path().unwrap())
            .open();

        assert_that!(
            sut.err(),
            eq Some(PublishSubscribeOpenError::TypeDefinitionHasNoRootType)
        );
    }

    #[conformance_test]
    pub fn open_fails_when_schema_declares_another_root_type<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let other_type_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let sut = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<u64>>()
            .flatbuffer_schema_path(other_type_schema_file.path().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(PublishSubscribeOpenError::IncompatibleTypes));
    }

    fn flatbuffer_type_detail() -> TypeDetail {
        TypeDetail::__internal_new_from_parts(TypeVariant::FixedSize, "iox2::Flatbuffer", 1, 1)
            .unwrap()
    }

    #[conformance_test]
    pub fn create_fails_when_the_payload_root_type_is_not_the_schemas<Sut: Service>() {
        const PAYLOAD_TYPE_NAME: &str = "iox2::Flatbuffer<Testing.DataProps>";

        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let type_detail =
            TypeDetail::__internal_new_from_parts(TypeVariant::FixedSize, PAYLOAD_TYPE_NAME, 1, 1)
                .unwrap();

        let sut = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .__internal_set_payload_type_details(&type_detail)
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .create()
        };

        assert_that!(sut.err(), eq Some(PublishSubscribeCreateError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn create_with_schema_bytes_stores_them<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();

        let sut = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .__internal_set_payload_type_details(&flatbuffer_type_detail())
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .create()
                .unwrap()
        };

        let type_definition = sut.type_definition().unwrap();
        let mut buffer = vec![0u8; type_definition.len() as usize];
        type_definition.read(&mut buffer).unwrap();
        assert_that!(schema::UNBOUNDED_DATA, eq buffer.as_slice());
    }

    #[conformance_test]
    pub fn open_with_schema_bytes_verifies_them<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let _sut_create = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();

        let same = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .__internal_set_payload_type_details(&flatbuffer_type_detail())
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .open()
        };
        let other = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .__internal_set_payload_type_details(&flatbuffer_type_detail())
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA_ALT)
                .open()
        };

        assert_that!(same, is_ok);
        assert_that!(other.err(), eq Some(PublishSubscribeOpenError::IncompatibleTypes));
    }

    #[conformance_test]
    pub fn open_with_schema_file_verifies_stored_schema_bytes<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let _sut_create = unsafe {
            node.service_builder(&service_name)
                .publish_subscribe::<[CustomPayloadMarker]>()
                .__internal_set_payload_type_details(&flatbuffer_type_detail())
                .__internal_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .create()
                .expect("the service is created")
        };

        let same_schema = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let same = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(same_schema.path().expect("the file has a path"))
            .open();
        let other_schema = create_typed_file_with_bytes(schema::UNBOUNDED_DATA_ALT, "bfbs");
        let other = node
            .service_builder(&service_name)
            .publish_subscribe::<Flatbuffer<UnboundedData>>()
            .flatbuffer_schema_path(other_schema.path().expect("the file has a path"))
            .open();

        assert_that!(same, is_ok);
        assert_that!(other.err(), eq Some(PublishSubscribeOpenError::IncompatibleTypes));
    }
}
