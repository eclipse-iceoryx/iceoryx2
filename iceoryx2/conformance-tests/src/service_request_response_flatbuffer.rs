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
pub mod service_request_response_flatbuffer {
    use alloc::vec;
    use flatbuffers::{FlatBufferBuilder, WIPOffset};
    use iceoryx2::service::builder::FlatbufferSchemaCompatibilityCheck;
    use iceoryx2::service::builder::request_response::{
        RequestResponseCreateError, RequestResponseOpenError,
    };
    use iceoryx2::service::marker::CustomPayloadMarker;
    use iceoryx2::service::messaging_pattern::MessagingPattern;
    use iceoryx2::service::port_factory::PortFactory;
    use iceoryx2::service::static_config::message_type_details::{TypeDetail, TypeVariant};
    use iceoryx2::service::{
        __internal_request_type_definition, __internal_response_type_definition, Service,
        marker::Flatbuffer,
    };
    use iceoryx2_bb_container::string::String as _;
    use iceoryx2_bb_elementary::allocation_strategy::AllocationStrategy;
    use iceoryx2_bb_flatbuffers_generated_support_files::binding::testing::{
        DataProps, Entry, EntryArgs, UnboundedData, UnboundedDataArgs, root_as_unbounded_data,
    };
    use iceoryx2_bb_flatbuffers_generated_support_files::schema::testing as schema;
    use iceoryx2_bb_posix::config::TEST_DIRECTORY;
    use iceoryx2_bb_posix::testing::*;
    use iceoryx2_bb_testing::assert_that;
    use iceoryx2_bb_testing_macros::conformance_test;
    use iceoryx2_cal::static_storage::StaticStorageView;
    use iceoryx2_testing::*;

    #[conformance_test]
    pub fn create_fails_when_no_schema_file_is_available_for_request<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, u64>()
            .create();

        assert_that!(sut.err(), eq Some(RequestResponseCreateError::UnableToAcquireTypeDefinition));
    }

    #[conformance_test]
    pub fn create_fails_when_no_schema_file_is_available_for_response<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<u64>>()
            .create();

        assert_that!(sut.err(), eq Some(RequestResponseCreateError::UnableToAcquireTypeDefinition));
    }

    #[conformance_test]
    pub fn request_type_definition_is_read_from_the_static_config<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let _service = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, u64>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();
        let details = Sut::details(
            &service_name,
            test.config(),
            MessagingPattern::RequestResponse,
        )
        .unwrap()
        .unwrap();

        let request =
            __internal_request_type_definition::<Sut>(test.config(), &details.static_details);
        let response =
            __internal_response_type_definition::<Sut>(test.config(), &details.static_details);

        assert_that!(request, eq Ok(Some(schema::UNBOUNDED_DATA.to_vec())));
        assert_that!(response, eq Ok(None));
    }

    #[conformance_test]
    pub fn response_type_definition_is_read_from_the_static_config<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");
        let _service = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<u64>>()
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create()
            .unwrap();
        let details = Sut::details(
            &service_name,
            test.config(),
            MessagingPattern::RequestResponse,
        )
        .unwrap()
        .unwrap();

        let request =
            __internal_request_type_definition::<Sut>(test.config(), &details.static_details);
        let response =
            __internal_response_type_definition::<Sut>(test.config(), &details.static_details);

        assert_that!(request, eq Ok(None));
        assert_that!(response, eq Ok(Some(schema::DATA_PROPS.to_vec())));
    }

    #[conformance_test]
    pub fn create_succeeds_with_request_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, u64>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn create_succeeds_with_response_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<u64>>()
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn create_succeeds_with_request_and_response_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn create_fails_when_wrong_suffix_is_used_in_request_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(&"whatever.fbs".try_into().unwrap())
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        assert_that!(sut.err(), eq Some(RequestResponseCreateError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn create_fails_when_wrong_suffix_is_used_in_response_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(&"whatever.fbs".try_into().unwrap())
            .create();

        assert_that!(sut.err(), eq Some(RequestResponseCreateError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_no_request_schema_file_is_available<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, u64>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, u64>()
            .open();

        assert_that!(sut.err(), eq Some(RequestResponseOpenError::UnableToAcquireTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_no_response_schema_file_is_available<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<u64>>()
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<u64>>()
            .open();

        assert_that!(sut.err(), eq Some(RequestResponseOpenError::UnableToAcquireTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_request_schema_file_is_not_the_same<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(RequestResponseOpenError::IncompatibleRequestOrResponseType));
    }

    #[conformance_test]
    pub fn open_fails_when_response_schema_file_is_not_the_same<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(RequestResponseOpenError::IncompatibleRequestOrResponseType));
    }

    #[conformance_test]
    pub fn open_succeeds_when_schema_content_is_identical<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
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
        let alt_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA_ALT, "bfbs");

        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<UnboundedData>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .create()
            .unwrap();

        let sut = unsafe {
            node.service_builder(&service_name)
                .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<UnboundedData>>()
                .request_flatbuffer_schema_path(alt_schema_file.path().unwrap())
                .response_flatbuffer_schema_path(schema_file.path().unwrap())
                .request_flatbuffer_schema_compatibility_check(
                    FlatbufferSchemaCompatibilityCheck::RootType,
                )
                .response_flatbuffer_schema_compatibility_check(
                    FlatbufferSchemaCompatibilityCheck::RootType,
                )
                .open()
                .unwrap()
        };

        let request_type_definition = sut.request_type_definition().unwrap();
        assert_that!(request_type_definition.len(), eq schema::UNBOUNDED_DATA.len() as u64);
        let mut buffer = vec![0u8; request_type_definition.len() as usize];
        request_type_definition.read(&mut buffer).unwrap();
        assert_that!(schema::UNBOUNDED_DATA, eq buffer.as_slice());

        let response_type_definition = sut.response_type_definition().unwrap();
        assert_that!(response_type_definition.len(), eq schema::UNBOUNDED_DATA_ALT.len() as u64);
        let mut buffer = vec![0u8; response_type_definition.len() as usize];
        response_type_definition.read(&mut buffer).unwrap();
        assert_that!(schema::UNBOUNDED_DATA_ALT, eq buffer.as_slice());
    }

    #[conformance_test]
    pub fn open_fails_when_wrong_suffix_is_used_in_request_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(&"whatever_blubb.fbs".try_into().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(RequestResponseOpenError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn open_fails_when_wrong_suffix_is_used_in_response_schema_file<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let alt_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(&"whatever_blubb.fbs".try_into().unwrap())
            .open();

        assert_that!(sut.err(), eq Some(RequestResponseOpenError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn schema_path_lookup_works_when_creating_a_service<Sut: Service>() {
        let mut test = Test::<Sut>::new();
        test.config_mut().global.service.flatbuffer_schema_path = Some(TEST_DIRECTORY);
        let node = test.create_node();
        let _schema_file = create_file_with_bytes_at(schema::UNBOUNDED_DATA, "unbounded_data.bfbs");
        let _alt_schema_file = create_file_with_bytes_at(schema::DATA_PROPS, "data_props.bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .create();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn schema_path_lookup_works_when_opening_a_service<Sut: Service>() {
        let mut test = Test::<Sut>::new();
        test.config_mut().global.service.flatbuffer_schema_path = Some(TEST_DIRECTORY);
        let node = test.create_node();
        let _schema_file = create_file_with_bytes_at(schema::UNBOUNDED_DATA, "unbounded_data.bfbs");
        let _alt_schema_file = create_file_with_bytes_at(schema::DATA_PROPS, "data_props.bfbs");

        let service_name = generate_service_name();
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .create();

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .open();

        assert_that!(sut, is_ok);
    }

    #[conformance_test]
    pub fn request_schema_is_identical_to_origin<Sut: Service>() {
        let mut test = Test::<Sut>::new();
        test.config_mut().global.service.flatbuffer_schema_path = Some(TEST_DIRECTORY);
        let node = test.create_node();
        let schema_file = create_file_with_bytes_at(schema::UNBOUNDED_DATA, "unbounded_data.bfbs");
        let alt_schema_file = create_file_with_bytes_at(schema::DATA_PROPS, "data_props.bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .create()
            .unwrap();

        let type_definition = sut.request_type_definition().unwrap();

        assert_that!(type_definition.len(), eq schema::UNBOUNDED_DATA.len() as u64);
        let mut buffer = vec![0u8; schema::UNBOUNDED_DATA.len()];
        type_definition.read(&mut buffer).unwrap();

        assert_that!(schema::UNBOUNDED_DATA, eq buffer.as_slice());
    }

    #[conformance_test]
    pub fn response_schema_is_identical_to_origin<Sut: Service>() {
        let mut test = Test::<Sut>::new();
        test.config_mut().global.service.flatbuffer_schema_path = Some(TEST_DIRECTORY);
        let node = test.create_node();
        let schema_file = create_file_with_bytes_at(schema::UNBOUNDED_DATA, "unbounded_data.bfbs");
        let alt_schema_file = create_file_with_bytes_at(schema::DATA_PROPS, "data_props.bfbs");

        let service_name = generate_service_name();
        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(schema_file.path().unwrap())
            .response_flatbuffer_schema_path(alt_schema_file.path().unwrap())
            .create()
            .unwrap();

        let type_definition = sut.response_type_definition().unwrap();

        assert_that!(type_definition.len(), eq schema::DATA_PROPS.len() as u64);
        let mut buffer = vec![0u8; schema::DATA_PROPS.len()];
        type_definition.read(&mut buffer).unwrap();

        assert_that!(schema::DATA_PROPS, eq buffer.as_slice());
    }

    fn produce_request_data<'a, Sut: Service + 'static>(
        builder: &mut FlatBufferBuilder<
            'static,
            iceoryx2::request_mut_uninit::FlatbufferMemory<Sut>,
        >,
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

    fn produce_response_data<'a, Sut: Service + 'static>(
        builder: &mut FlatBufferBuilder<
            'static,
            iceoryx2::response_mut_uninit::FlatbufferMemory<Sut>,
        >,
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

    ////////////////////////////////////////////
    // REQUEST TESTS
    ////////////////////////////////////////////

    #[conformance_test]
    pub fn sending_request_works<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();
        let server = sut.server_builder().create().unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data = produce_request_data(
            builder,
            "The Hoff is looking for padding bytes.",
            551,
            661,
            11,
        );
        let _pending_response = request.assume_init(unbounded_data).send().unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let unbounded_data = active_request.payload_root().unwrap();

        assert_that!(unbounded_data.title(), eq Some("The Hoff is looking for padding bytes."));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 11);

        for i in 0..11 {
            assert_that!(unbounded_data.entries().unwrap().get(i).data_1(), eq 551);
            assert_that!(unbounded_data.entries().unwrap().get(i).data_2(), eq 661);
        }
    }

    fn client_allocates_more_memory_when_initial_reserve_is_out<Sut: Service + 'static>(
        allocation_strategy: AllocationStrategy,
    ) {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(allocation_strategy)
            .create()
            .unwrap();
        let server = sut.server_builder().create().unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data = produce_request_data(
            builder,
            "Not another request, gimme cheese!",
            4712,
            4710,
            50,
        );
        let _pending_response = request.assume_init(unbounded_data).send().unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let unbounded_data = active_request.payload_root().unwrap();

        assert_that!(unbounded_data.title(), eq Some("Not another request, gimme cheese!"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 50);
        for n in 0..50 {
            assert_that!(unbounded_data.entries().unwrap().get(n).data_1(), eq 4712);
            assert_that!(unbounded_data.entries().unwrap().get(n).data_2(), eq 4710);
        }
    }

    #[conformance_test]
    pub fn client_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_power_of_two<
        Sut: Service + 'static,
    >() {
        client_allocates_more_memory_when_initial_reserve_is_out::<Sut>(
            AllocationStrategy::PowerOfTwo,
        );
    }

    #[conformance_test]
    pub fn client_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_best_fit<
        Sut: Service + 'static,
    >() {
        client_allocates_more_memory_when_initial_reserve_is_out::<Sut>(
            AllocationStrategy::BestFit,
        );
    }

    #[should_panic]
    #[conformance_test]
    pub fn client_does_not_allocate_when_allocation_strategy_is_static<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(AllocationStrategy::Static)
            .create()
            .unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();

        // panics here. flatbuffer handles out-of-memory from the allocator always with a panic and
        // does not support any clean error handling
        let _title = builder.create_string("oh no more memory");
    }

    #[conformance_test]
    pub fn request_data_can_be_reconstructed_from_payload_bytes<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();
        let server = sut.server_builder().create().unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data = produce_request_data(builder, "Whoop dii doo", 1144, 1155, 11);
        let _pending_response = request.assume_init(unbounded_data).send().unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let unbounded_data = root_as_unbounded_data(active_request.payload_bytes()).unwrap();

        assert_that!(unbounded_data.title(), eq Some("Whoop dii doo"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 11);
        for n in 0..11 {
            assert_that!(unbounded_data.entries().unwrap().get(n).data_1(), eq 1144);
            assert_that!(unbounded_data.entries().unwrap().get(n).data_2(), eq 1155);
        }
    }

    #[conformance_test]
    pub fn client_can_read_its_own_serialized_data<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data =
            produce_request_data(builder, "dogs do not have a belly button", 980128, 5551, 10);
        let request = request.assume_init(unbounded_data);

        let verify = |unbounded_data: UnboundedData<'_>| {
            assert_that!(unbounded_data.title(), eq Some("dogs do not have a belly button"));
            assert_that!(unbounded_data.entries().unwrap().len(), eq 10);
            for n in 0..10 {
                assert_that!(unbounded_data.entries().unwrap().get(n).data_1(), eq 980128);
                assert_that!(unbounded_data.entries().unwrap().get(n).data_2(), eq 5551);
            }
        };

        verify(request.payload_root().unwrap());

        let pending_response = request.send().unwrap();
        verify(pending_response.payload_root().unwrap());
    }

    #[conformance_test]
    pub fn request_with_user_header_works<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .request_user_header::<u128>()
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();
        let server = sut.server_builder().create().unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data =
            produce_request_data(builder, "banana joe is the new sonnenscheiner", 892, 895, 1);
        let mut request = request.assume_init(unbounded_data);
        *request.user_header_mut() = 891;
        let _pending_response = request.send().unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let unbounded_data = active_request.payload_root().unwrap();

        assert_that!(*active_request.user_header(), eq 891);
        assert_that!(unbounded_data.title(), eq Some("banana joe is the new sonnenscheiner"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 1);
        assert_that!(unbounded_data.entries().unwrap().get(0).data_1(), eq 892);
        assert_that!(unbounded_data.entries().unwrap().get(0).data_2(), eq 895);
    }

    fn request_user_header_and_dynamic_reallocation_works<Sut: Service + 'static>(
        allocation_strategy: AllocationStrategy,
    ) {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .request_user_header::<u128>()
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(allocation_strategy)
            .create()
            .unwrap();
        let server = sut.server_builder().create().unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data = produce_request_data(
            builder,
            "Nala you have dirt on your snoot. What did you hide?",
            91,
            82,
            50,
        );
        let mut request = request.assume_init(unbounded_data);
        *request.user_header_mut() = 737373;
        request.send().unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let unbounded_data = active_request.payload_root().unwrap();

        assert_that!(*active_request.user_header(), eq 737373);
        assert_that!(unbounded_data.title(), eq Some("Nala you have dirt on your snoot. What did you hide?"));
        assert_that!(unbounded_data.entries().unwrap().len(), eq 50);
        for i in 0..50 {
            assert_that!(unbounded_data.entries().unwrap().get(i).data_1(), eq 91);
            assert_that!(unbounded_data.entries().unwrap().get(i).data_2(), eq 82);
        }
    }

    #[conformance_test]
    pub fn request_user_header_and_dynamic_reallocation_works_with_allocation_strategy_power_of_two<
        Sut: Service + 'static,
    >() {
        request_user_header_and_dynamic_reallocation_works::<Sut>(AllocationStrategy::PowerOfTwo);
    }

    #[conformance_test]
    pub fn request_user_header_and_dynamic_reallocation_works_with_allocation_strategy_best_fit<
        Sut: Service + 'static,
    >() {
        request_user_header_and_dynamic_reallocation_works::<Sut>(AllocationStrategy::BestFit);
    }

    #[conformance_test]
    pub fn request_serialized_bytes_are_identical_on_client_and_server_side<
        Sut: Service + 'static,
    >() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut
            .client_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(AllocationStrategy::PowerOfTwo)
            .create()
            .unwrap();
        let server = sut.server_builder().create().unwrap();

        let mut request = client.loan_flatbuffer().unwrap();
        let builder = request.flatbuffer_builder();
        let unbounded_data =
            produce_request_data(builder, "Where is the cheese?", 79102, 7641728, 50);
        let request = request.assume_init(unbounded_data);
        let bytes = request.payload_bytes().to_vec();
        let pending_response = request.send().unwrap();
        assert_that!(pending_response.payload_bytes(), eq & bytes);

        let active_request = server.receive().unwrap().unwrap();
        assert_that!(active_request.payload_bytes(), eq & bytes);
    }

    ////////////////////////////////////////////
    // RESPONSE TESTS
    ////////////////////////////////////////////

    #[conformance_test]
    pub fn sending_response_works<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();

        let pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        let data = produce_response_data(
            builder,
            "Look, there the Hoff rides on Hypnotoad.",
            4567,
            98776,
            25,
        );
        response.assume_init(data).send().unwrap();

        let response = pending_response.receive().unwrap().unwrap();
        let data = response.payload_root().unwrap();

        assert_that!(data.title(), eq Some("Look, there the Hoff rides on Hypnotoad."));
        assert_that!(data.entries().unwrap().len(), eq 25);
        for i in 0..25 {
            assert_that!(data.entries().unwrap().get(i).data_1(), eq 4567);
            assert_that!(data.entries().unwrap().get(i).data_2(), eq 98776);
        }
    }

    fn server_allocates_more_memory_when_initial_reserve_is_out<Sut: Service + 'static>(
        allocation_strategy: AllocationStrategy,
    ) {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(allocation_strategy)
            .create()
            .unwrap();

        let pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        let data = produce_response_data(
            builder,
            "Sleepy Nala dreams of the Big Hunt.",
            9191,
            1919,
            50,
        );
        response.assume_init(data).send().unwrap();

        let response = pending_response.receive().unwrap().unwrap();
        let data = response.payload_root().unwrap();

        assert_that!(data.title(), eq Some("Sleepy Nala dreams of the Big Hunt."));
        assert_that!(data.entries().unwrap().len(), eq 50);
        for i in 0..50 {
            assert_that!(data.entries().unwrap().get(i).data_1(), eq 9191);
            assert_that!(data.entries().unwrap().get(i).data_2(), eq 1919);
        }
    }

    #[conformance_test]
    pub fn server_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_power_of_two<
        Sut: Service + 'static,
    >() {
        server_allocates_more_memory_when_initial_reserve_is_out::<Sut>(
            AllocationStrategy::PowerOfTwo,
        );
    }

    #[conformance_test]
    pub fn server_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_best_fit<
        Sut: Service + 'static,
    >() {
        server_allocates_more_memory_when_initial_reserve_is_out::<Sut>(
            AllocationStrategy::BestFit,
        );
    }

    #[should_panic]
    #[conformance_test]
    pub fn server_does_not_allocate_more_memory_when_allocation_strategy_is_static<
        Sut: Service + 'static,
    >() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(AllocationStrategy::Static)
            .create()
            .unwrap();

        let _pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        // panics here. flatbuffer handles out-of-memory from the allocator always with a panic and
        // does not support any clean error handling
        let _title = builder.create_string("oh no more memory");
    }

    #[conformance_test]
    pub fn response_data_can_be_reconstructed_from_payload_bytes<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();

        let pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        let data =
            produce_response_data(builder, "Get ready for the hunt Miss Nala!", 1111, 2222, 30);
        response.assume_init(data).send().unwrap();

        let response = pending_response.receive().unwrap().unwrap();
        let data = root_as_unbounded_data(response.payload_bytes()).unwrap();

        assert_that!(data.title(), eq Some("Get ready for the hunt Miss Nala!"));
        assert_that!(data.entries().unwrap().len(), eq 30);
        for i in 0..30 {
            assert_that!(data.entries().unwrap().get(i).data_1(), eq 1111);
            assert_that!(data.entries().unwrap().get(i).data_2(), eq 2222);
        }
    }

    #[conformance_test]
    pub fn server_can_read_its_own_serialized_data<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();

        let _pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        let data = produce_response_data(builder, "Sceptical hippo is sceptical", 33333, 44444, 44);
        let response = response.assume_init(data);
        let data = root_as_unbounded_data(response.payload_bytes()).unwrap();

        assert_that!(data.title(), eq Some("Sceptical hippo is sceptical"));
        assert_that!(data.entries().unwrap().len(), eq 44);
        for i in 0..44 {
            assert_that!(data.entries().unwrap().get(i).data_1(), eq 33333);
            assert_that!(data.entries().unwrap().get(i).data_2(), eq 44444);
        }
    }

    #[conformance_test]
    pub fn response_with_user_header_works<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .response_user_header::<u128>()
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(4096)
            .create()
            .unwrap();

        let pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        let data =
            produce_response_data(builder, "Where did the sceptical hippo go?", 555, 6666, 5);
        let mut response = response.assume_init(data);
        *response.user_header_mut() = 889911;
        response.send().unwrap();

        let response = pending_response.receive().unwrap().unwrap();
        let data = root_as_unbounded_data(response.payload_bytes()).unwrap();

        assert_that!(data.title(), eq Some("Where did the sceptical hippo go?"));
        assert_that!(data.entries().unwrap().len(), eq 5);
        for i in 0..5 {
            assert_that!(data.entries().unwrap().get(i).data_1(), eq 555);
            assert_that!(data.entries().unwrap().get(i).data_2(), eq 6666);
        }
    }

    fn response_with_user_header_and_dynamic_reallocation<Sut: Service + 'static>(
        allocation_strategy: AllocationStrategy,
    ) {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<u64, Flatbuffer<UnboundedData>>()
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .response_user_header::<u128>()
            .create()
            .unwrap();

        let client = sut.client_builder().create().unwrap();
        let server = sut
            .server_builder()
            .initial_reserved_memory(1)
            .allocation_strategy(allocation_strategy)
            .create()
            .unwrap();

        let pending_response = client.send_copy(0).unwrap();

        let active_request = server.receive().unwrap().unwrap();
        let mut response = active_request.loan_flatbuffer().unwrap();
        let builder = response.flatbuffer_builder();
        let data = produce_response_data(builder, "Dyn dyn dyn - whoops - plumps", 5155, 61666, 50);
        let mut response = response.assume_init(data);
        *response.user_header_mut() = 981723;
        response.send().unwrap();

        let response = pending_response.receive().unwrap().unwrap();
        let data = root_as_unbounded_data(response.payload_bytes()).unwrap();

        assert_that!(data.title(), eq Some("Dyn dyn dyn - whoops - plumps"));
        assert_that!(data.entries().unwrap().len(), eq 50);
        for i in 0..5 {
            assert_that!(data.entries().unwrap().get(i).data_1(), eq 5155);
            assert_that!(data.entries().unwrap().get(i).data_2(), eq 61666);
        }
    }

    #[conformance_test]
    pub fn response_with_user_header_and_dynamic_reallocation_with_allocation_strategy_power_of_two_works<
        Sut: Service + 'static,
    >() {
        response_with_user_header_and_dynamic_reallocation::<Sut>(AllocationStrategy::PowerOfTwo);
    }

    #[conformance_test]
    pub fn response_with_user_header_and_dynamic_reallocation_with_allocation_strategy_best_fit<
        Sut: Service + 'static,
    >() {
        response_with_user_header_and_dynamic_reallocation::<Sut>(AllocationStrategy::BestFit);
    }

    #[conformance_test]
    pub fn create_records_the_root_types_of_the_schemas<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let request = &sut.static_config().request_message_type_details().payload;
        let response = &sut.static_config().response_message_type_details().payload;
        assert_that!(request.type_name().as_str(), eq "iox2::Flatbuffer<Testing.UnboundedData>");
        assert_that!(response.type_name().as_str(), eq "iox2::Flatbuffer<Testing.DataProps>");
    }

    #[conformance_test]
    pub fn create_fails_when_request_schema_declares_no_root_type<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::NO_ROOT_TYPE, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create();

        assert_that!(
            sut.err(),
            eq Some(RequestResponseCreateError::TypeDefinitionHasNoRootType)
        );
    }

    #[conformance_test]
    pub fn create_fails_when_response_schema_declares_no_root_type<Sut: Service>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::NO_ROOT_TYPE, "bfbs");

        let sut = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<u64>, Flatbuffer<u64>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create();

        assert_that!(
            sut.err(),
            eq Some(RequestResponseCreateError::TypeDefinitionHasNoRootType)
        );
    }

    fn flatbuffer_type_detail() -> TypeDetail {
        TypeDetail::__internal_new_from_parts(TypeVariant::FixedSize, "iox2::Flatbuffer", 1, 1)
            .unwrap()
    }

    #[conformance_test]
    pub fn create_fails_when_the_request_root_type_is_not_the_schemas<Sut: Service>() {
        const REQUEST_TYPE_NAME: &str = "iox2::Flatbuffer<Testing.DataProps>";

        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let type_detail =
            TypeDetail::__internal_new_from_parts(TypeVariant::FixedSize, REQUEST_TYPE_NAME, 1, 1)
                .unwrap();

        let sut = unsafe {
            node.service_builder(&service_name)
                .request_response::<[CustomPayloadMarker], [CustomPayloadMarker]>()
                .__internal_set_request_payload_type_details(&type_detail)
                .__internal_set_response_payload_type_details(&flatbuffer_type_detail())
                .__internal_request_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .__internal_response_flatbuffer_schema(schema::DATA_PROPS)
                .create()
        };

        assert_that!(sut.err(), eq Some(RequestResponseCreateError::InvalidTypeDefinition));
    }

    #[conformance_test]
    pub fn create_with_schema_bytes_stores_them<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();

        let sut = unsafe {
            node.service_builder(&service_name)
                .request_response::<[CustomPayloadMarker], [CustomPayloadMarker]>()
                .__internal_set_request_payload_type_details(&flatbuffer_type_detail())
                .__internal_set_response_payload_type_details(&flatbuffer_type_detail())
                .__internal_request_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .__internal_response_flatbuffer_schema(schema::DATA_PROPS)
                .create()
                .unwrap()
        };

        let request_type_definition = sut.request_type_definition().unwrap();
        let mut buffer = vec![0u8; request_type_definition.len() as usize];
        request_type_definition.read(&mut buffer).unwrap();
        assert_that!(schema::UNBOUNDED_DATA, eq buffer.as_slice());

        let response_type_definition = sut.response_type_definition().unwrap();
        let mut buffer = vec![0u8; response_type_definition.len() as usize];
        response_type_definition.read(&mut buffer).unwrap();
        assert_that!(schema::DATA_PROPS, eq buffer.as_slice());
    }

    #[conformance_test]
    pub fn open_with_schema_bytes_verifies_them<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");
        let _sut_create = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(request_schema_file.path().unwrap())
            .response_flatbuffer_schema_path(response_schema_file.path().unwrap())
            .create()
            .unwrap();

        let same = unsafe {
            node.service_builder(&service_name)
                .request_response::<[CustomPayloadMarker], [CustomPayloadMarker]>()
                .__internal_set_request_payload_type_details(&flatbuffer_type_detail())
                .__internal_set_response_payload_type_details(&flatbuffer_type_detail())
                .__internal_request_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .__internal_response_flatbuffer_schema(schema::DATA_PROPS)
                .open()
        };
        let swapped = unsafe {
            node.service_builder(&service_name)
                .request_response::<[CustomPayloadMarker], [CustomPayloadMarker]>()
                .__internal_set_request_payload_type_details(&flatbuffer_type_detail())
                .__internal_set_response_payload_type_details(&flatbuffer_type_detail())
                .__internal_request_flatbuffer_schema(schema::DATA_PROPS)
                .__internal_response_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .open()
        };

        assert_that!(same, is_ok);
        assert_that!(
            swapped.err(),
            eq Some(RequestResponseOpenError::IncompatibleRequestOrResponseType)
        );
    }

    #[conformance_test]
    pub fn open_with_schema_files_verifies_stored_schema_bytes<Sut: Service + 'static>() {
        let test = Test::<Sut>::new();
        let node = test.create_node();
        let service_name = generate_service_name();
        let _sut_create = unsafe {
            node.service_builder(&service_name)
                .request_response::<[CustomPayloadMarker], [CustomPayloadMarker]>()
                .__internal_set_request_payload_type_details(&flatbuffer_type_detail())
                .__internal_set_response_payload_type_details(&flatbuffer_type_detail())
                .__internal_request_flatbuffer_schema(schema::UNBOUNDED_DATA)
                .__internal_response_flatbuffer_schema(schema::DATA_PROPS)
                .create()
                .expect("the service is created")
        };

        let request_schema_file = create_typed_file_with_bytes(schema::UNBOUNDED_DATA, "bfbs");
        let response_schema_file = create_typed_file_with_bytes(schema::DATA_PROPS, "bfbs");
        let same = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(
                request_schema_file.path().expect("the file has a path"),
            )
            .response_flatbuffer_schema_path(
                response_schema_file.path().expect("the file has a path"),
            )
            .open();
        let swapped = node
            .service_builder(&service_name)
            .request_response::<Flatbuffer<UnboundedData>, Flatbuffer<DataProps>>()
            .request_flatbuffer_schema_path(
                response_schema_file.path().expect("the file has a path"),
            )
            .response_flatbuffer_schema_path(
                request_schema_file.path().expect("the file has a path"),
            )
            .open();

        assert_that!(same, is_ok);
        assert_that!(
            swapped.err(),
            eq Some(RequestResponseOpenError::IncompatibleRequestOrResponseType)
        );
    }
}
