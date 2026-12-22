# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache Software License 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
# which is available at https://opensource.org/licenses/MIT.
#
# SPDX-License-Identifier: Apache-2.0 OR MIT

import ctypes
import gc

# fmt: off
import iceoryx2 as iox2
import pytest
from flatbuffer_types.Helper import (create_unbounded_data,
                                     flatbuffer_tests_schema_path,
                                     get_schema_file)
from unbounded_data_generated import UnboundedData

# fmt: on

service_types = [iox2.ServiceType.Ipc, iox2.ServiceType.Local]

schema_unbounded = "unbounded_data.bfbs"
schema_unbounded_alt = "unbounded_data_alt.bfbs"
schema_incompatible = "incompatible_data.bfbs"


@pytest.mark.parametrize("service_type", service_types)
def test_create_fails_when_no_schema_file_is_available(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    with pytest.raises(iox2.PublishSubscribeCreateError) as exc_info:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).create()

    assert str(exc_info.value) == "UnableToAcquireTypeDefinition"


@pytest.mark.parametrize("service_type", service_types)
def test_create_succeeds_with_schema_file(
    service_type: iox2.ServiceType,
) -> None:
    schema_file_path = get_schema_file(schema_unbounded)
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    try:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).flatbuffer_schema_path(schema_file_path).create()
    except iox2.PublishSubscribeCreateError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_open_fails_when_no_schema_file_is_available(
    service_type: iox2.ServiceType,
) -> None:
    schema_file_path = get_schema_file(schema_unbounded)
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    try:
        _sut = (
            node.service_builder(service_name)
            .publish_subscribe(iox2.Flatbuffer[UnboundedData])
            .flatbuffer_schema_path(schema_file_path)
            .create()
        )
    except iox2.PublishSubscribeCreateError:
        assert False

    with pytest.raises(iox2.PublishSubscribeOpenError) as exc_info:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).open()

    assert str(exc_info.value) == "UnableToAcquireTypeDefinition"


@pytest.mark.parametrize("service_type", service_types)
def test_open_fails_schema_is_not_the_same(
    service_type: iox2.ServiceType,
) -> None:
    schema_file_path = get_schema_file(schema_unbounded)
    alt_schema_file_path = get_schema_file(schema_incompatible)
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    try:
        _sut = (
            node.service_builder(service_name)
            .publish_subscribe(iox2.Flatbuffer[UnboundedData])
            .flatbuffer_schema_path(schema_file_path)
            .create()
        )
    except iox2.PublishSubscribeCreateError:
        assert False

    with pytest.raises(iox2.PublishSubscribeOpenError) as exc_info:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).flatbuffer_schema_path(alt_schema_file_path).open()

    assert str(exc_info.value) == "IncompatibleTypes"


@pytest.mark.parametrize("service_type", service_types)
def test_open_succeeds_when_schema_content_is_identical(
    service_type: iox2.ServiceType,
) -> None:
    schema_file_path = get_schema_file(schema_unbounded)
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    try:
        _sut = (
            node.service_builder(service_name)
            .publish_subscribe(iox2.Flatbuffer[UnboundedData])
            .flatbuffer_schema_path(schema_file_path)
            .create()
        )
    except iox2.PublishSubscribeCreateError:
        assert False

    try:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).flatbuffer_schema_path(schema_file_path).open()
    except iox2.PublishSubscribeOpenError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_open_succeeds_when_schema_content_differs_but_root_type_matches(
    service_type: iox2.ServiceType,
) -> None:
    schema_file_path = get_schema_file(schema_unbounded)
    alt_schema_file_path = get_schema_file(schema_unbounded_alt)
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    try:
        _sut = (
            node.service_builder(service_name)
            .publish_subscribe(iox2.Flatbuffer[UnboundedData])
            .flatbuffer_schema_path(schema_file_path)
            .create()
        )
    except iox2.PublishSubscribeCreateError:
        assert False

    try:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).flatbuffer_schema_path(
            alt_schema_file_path
        ).flatbuffer_schema_compatibility_check(
            iox2.FlatbufferSchemaCompatibilityCheck.RootType
        ).open()
    except iox2.PublishSubscribeOpenError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_schema_path_lookup_works_when_creating_a_service(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    config.global_cfg.service.flatbuffer_schema_path = flatbuffer_tests_schema_path()

    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()

    try:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).create()
    except iox2.PublishSubscribeCreateError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_schema_path_lookup_works_when_opening_a_service(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    config.global_cfg.service.flatbuffer_schema_path = flatbuffer_tests_schema_path()

    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    try:
        _sut = (
            node.service_builder(service_name)
            .publish_subscribe(iox2.Flatbuffer[UnboundedData])
            .flatbuffer_schema_path(schema_file_path)
            .create()
        )
    except iox2.PublishSubscribeCreateError:
        assert False

    try:
        node.service_builder(service_name).publish_subscribe(
            iox2.Flatbuffer[UnboundedData]
        ).open()
    except iox2.PublishSubscribeOpenError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_publish_subscribe_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = sut.publisher_builder().initial_reserved_memory(4096).create()
    subscriber = sut.subscriber_builder().create()

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 123)
    sample = sample.assume_init(unbounded_data)
    sample.send()

    received = subscriber.receive()
    assert received is not None
    data = received.payload_root()
    assert data.Entries(0).Data1() == 123


@pytest.mark.parametrize("service_type", service_types)
def test_publisher_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_power_of_two(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = (
        sut.publisher_builder()
        .initial_reserved_memory(1)
        .allocation_strategy(iox2.AllocationStrategy.PowerOfTwo)
        .create()
    )
    subscriber = sut.subscriber_builder().create()

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 78)
    sample = sample.assume_init(unbounded_data)
    sample.send()

    received = subscriber.receive()
    assert received is not None
    data = received.payload_root()
    assert data.Entries(0).Data1() == 78


@pytest.mark.parametrize("service_type", service_types)
def test_publisher_allocates_more_memory_when_initial_reserve_is_out_with_allocation_strategy_best_fit(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = (
        sut.publisher_builder()
        .initial_reserved_memory(1)
        .allocation_strategy(iox2.AllocationStrategy.BestFit)
        .create()
    )
    subscriber = sut.subscriber_builder().create()

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 991)
    sample = sample.assume_init(unbounded_data)
    sample.send()

    received = subscriber.receive()
    assert received is not None
    data = received.payload_root()
    assert data.Entries(0).Data1() == 991


@pytest.mark.parametrize("service_type", service_types)
def test_publisher_does_not_allocate_when_allocation_strategy_is_static(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = (
        sut.publisher_builder()
        .initial_reserved_memory(1)
        .allocation_strategy(iox2.AllocationStrategy.Static)
        .create()
    )

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 991)

    with pytest.raises(iox2.AllocationGrowError):
        sample = sample.assume_init(unbounded_data)


@pytest.mark.parametrize("service_type", service_types)
def test_data_can_be_reconstructed_from_payload_bytes(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = sut.publisher_builder().initial_reserved_memory(4096).create()
    subscriber = sut.subscriber_builder().create()

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 44)
    sample = sample.assume_init(unbounded_data)
    sample.send()

    received = subscriber.receive()
    assert received is not None
    data = UnboundedData.GetRootAs(received.payload_bytes().as_memory_view(), 0)
    assert data.Entries(0).Data1() == 44


@pytest.mark.parametrize("service_type", service_types)
def test_publisher_can_read_its_own_serialized_data(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = sut.publisher_builder().initial_reserved_memory(4096).create()

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 123)
    sample = sample.assume_init(unbounded_data)

    data = UnboundedData.GetRootAs(sample.payload_bytes().as_memory_view(), 0)
    assert data.Entries(0).Data1() == 123


@pytest.mark.parametrize("service_type", service_types)
def test_publish_subscribe_with_user_header_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .user_header(ctypes.c_uint64)
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = sut.publisher_builder().initial_reserved_memory(4096).create()
    subscriber = sut.subscriber_builder().create()

    sample = publisher.loan_flatbuffer()
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 91912)
    sample = sample.assume_init(unbounded_data)
    sample.user_header().contents.value = 4456411
    sample.send()

    received = subscriber.receive()
    assert received is not None
    assert received.user_header().contents.value == 4456411

    data = received.payload_root()
    assert data.Entries(0).Data1() == 91912


@pytest.mark.parametrize("service_type", service_types)
def test_publish_subscribe_with_user_header_and_payload_resize_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .user_header(ctypes.c_uint64)
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = (
        sut.publisher_builder()
        .initial_reserved_memory(1)
        .allocation_strategy(iox2.AllocationStrategy.PowerOfTwo)
        .create()
    )
    subscriber = sut.subscriber_builder().create()

    sample = publisher.loan_flatbuffer()
    sample.user_header().contents.value = 1146544
    builder = sample.flatbuffer_builder()
    unbounded_data = create_unbounded_data(builder, 21919)
    sample = sample.assume_init(unbounded_data)
    sample.send()

    received = subscriber.receive()
    assert received is not None
    assert received.user_header().contents.value == 1146544

    data = received.payload_root()
    assert data.Entries(0).Data1() == 21919


@pytest.mark.parametrize("service_type", service_types)
def test_builder_is_cleaned_up_when_sample_is_initialized(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .user_header(ctypes.c_uint64)
        .flatbuffer_schema_path(schema_file_path)
        .create()
    )

    publisher = (
        sut.publisher_builder()
        .initial_reserved_memory(1)
        .allocation_strategy(iox2.AllocationStrategy.PowerOfTwo)
        .create()
    )

    for _ in range(1000):
        sample = publisher.loan_flatbuffer()
        builder = sample.flatbuffer_builder()
        unbounded_data = create_unbounded_data(builder, 91912)
        sample = sample.assume_init(unbounded_data)
        assert len(builder.Bytes) <= 256


@pytest.mark.parametrize("service_type", service_types)
def test_payload_root_keeps_sample_alive_until_it_is_dropped(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    service_name = iox2.testing.generate_service_name()
    schema_file_path = get_schema_file(schema_unbounded)

    sut = (
        node.service_builder(service_name)
        .publish_subscribe(iox2.Flatbuffer[UnboundedData])
        .flatbuffer_schema_path(schema_file_path)
        .subscriber_max_borrowed_samples(1)
        .subscriber_max_buffer_size(2)
        .create()
    )

    publisher = sut.publisher_builder().initial_reserved_memory(4096).create()
    subscriber = sut.subscriber_builder().create()

    for value in [44, 45]:
        sample = publisher.loan_flatbuffer()
        unbounded_data = create_unbounded_data(sample.flatbuffer_builder(), value)
        sample.assume_init(unbounded_data).send()

    data = subscriber.receive().payload_root()
    gc.collect()

    with pytest.raises(iox2.ReceiveError):
        subscriber.receive()
    assert data.Entries(0).Data1() == 44

    del data
    gc.collect()

    received = subscriber.receive()
    assert received is not None
    assert received.payload_bytes().as_memory_view().readonly
    assert received.payload_root().Entries(0).Data1() == 45
