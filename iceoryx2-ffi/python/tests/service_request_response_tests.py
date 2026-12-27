# Copyright (c) 2025 Contributors to the Eclipse Foundation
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

import iceoryx2 as iox2
import pytest

service_types = [iox2.ServiceType.Ipc, iox2.ServiceType.Local]


class Payload(ctypes.Structure):
    _fields_ = [("data", ctypes.c_ubyte)]


class LargePayload(ctypes.Structure):
    _fields_ = [("data", ctypes.c_ulonglong)]


@pytest.mark.parametrize("service_type", service_types)
def test_send_and_receive_request_with_memmove_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    number_of_requests = 5

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, Payload)
        .max_active_requests_per_client(number_of_requests)
        .enable_fire_and_forget_requests(True)
        .create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    for i in range(0, number_of_requests):
        request_payload = Payload(data=19 + i)
        request_uninit = client.loan_uninit()
        ctypes.memmove(
            request_uninit.payload_ptr,
            ctypes.byref(request_payload),
            ctypes.sizeof(Payload),
        )
        request = request_uninit.assume_init()
        request.send()

    for i in range(0, number_of_requests):
        assert server.has_requests
        request = server.receive()
        assert request is not None
        request_payload = Payload(data=0)
        ctypes.memmove(
            ctypes.byref(request_payload),
            request.payload_ptr,
            ctypes.sizeof(Payload),
        )
        assert request_payload.data == 19 + i

    assert not server.has_requests


@pytest.mark.parametrize("service_type", service_types)
def test_send_and_receive_responses_with_memmove_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    number_of_responses = 5

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, Payload)
        .max_response_buffer_size(number_of_responses)
        .enable_fire_and_forget_requests(True)
        .create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()
    pending_response = client.send_copy(Payload(data=12))

    active_request = server.receive()

    for i in range(0, number_of_responses):
        response_payload = Payload(data=3 + 2 * i)
        response_uninit = active_request.loan_uninit()
        ctypes.memmove(
            response_uninit.payload_ptr,
            ctypes.byref(response_payload),
            ctypes.sizeof(Payload),
        )
        response = response_uninit.assume_init()
        response.send()

    for i in range(0, number_of_responses):
        assert pending_response.has_response
        response = pending_response.receive()
        payload = Payload(data=0)
        ctypes.memmove(
            ctypes.byref(payload), response.payload_ptr, ctypes.sizeof(Payload)
        )
        assert payload.data == 3 + 2 * i

    assert not pending_response.has_response


@pytest.mark.parametrize("service_type", service_types)
def test_send_and_receive_request_with_sendcopy_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    pending_response = client.send_copy(Payload(data=87))
    active_request = server.receive()

    assert active_request.payload().contents.data == 87
    active_request.send_copy(Payload(data=33))

    response = pending_response.receive()
    assert response.payload().contents.data == 33


@pytest.mark.parametrize("service_type", service_types)
def test_send_with_request_user_header_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, Payload)
        .request_header(ctypes.c_uint64)
        .create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    request_uninit = client.loan_uninit()
    ctypes.memmove(request_uninit.user_header_ptr, ctypes.byref(ctypes.c_uint64(89)), 8)
    assert request_uninit.user_header().contents.value == 89

    request = request_uninit.assume_init()
    assert request.user_header().contents.value == 89
    _pending_response = request.send()

    active_request = server.receive()
    assert active_request.user_header().contents.value == 89


@pytest.mark.parametrize("service_type", service_types)
def test_send_with_response_user_header_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, Payload)
        .response_header(ctypes.c_uint64)
        .create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    request_uninit = client.loan_uninit()
    request = request_uninit.assume_init()
    pending_response = request.send()

    active_request = server.receive()
    response_uninit = active_request.loan_uninit()
    ctypes.memmove(
        response_uninit.user_header_ptr, ctypes.byref(ctypes.c_uint64(44)), 8
    )
    assert response_uninit.user_header().contents.value == 44
    response = response_uninit.assume_init()
    assert response.user_header().contents.value == 44
    response.send()

    response = pending_response.receive()
    assert response.user_header().contents.value == 44


@pytest.mark.parametrize("service_type", service_types)
def test_send_with_request_system_header_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    request_uninit = client.loan_uninit()

    assert request_uninit.header.client_id == client.id
    assert request_uninit.header.number_of_elements == 1

    request = request_uninit.assume_init()

    assert request.header.client_id == client.id
    assert request.header.number_of_elements == 1

    _pending_response = request.send()

    active_request = server.receive()

    assert active_request.header.client_id == client.id
    assert active_request.header.number_of_elements == 1


@pytest.mark.parametrize("service_type", service_types)
def test_send_with_response_system_header_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    request_uninit = client.loan_uninit()
    request = request_uninit.assume_init()
    pending_response = request.send()

    active_request = server.receive()
    response_uninit = active_request.loan_uninit()

    assert response_uninit.header.server_id == server.id
    assert response_uninit.header.number_of_elements == 1

    response = response_uninit.assume_init()

    assert response.header.server_id == server.id
    assert response.header.number_of_elements == 1

    response.send()

    response = pending_response.receive()

    assert response.header.server_id == server.id
    assert response.header.number_of_elements == 1


@pytest.mark.parametrize("service_type", service_types)
def test_override_request_preallocation_to_one_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(ctypes.c_uint64, ctypes.c_uint64)
        .max_loaned_requests(2)
        .create()
    )

    client = service.client_builder().override_request_preallocation(1).create()
    _request = client.loan_uninit()

    with pytest.raises(iox2.LoanError):
        client.loan_uninit()


@pytest.mark.parametrize("service_type", service_types)
def test_override_response_preallocation_to_one_works(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, Payload)
        .response_header(ctypes.c_uint64)
        .create()
    )

    client = service.client_builder().create()
    server = (
        service.server_builder()
        .max_loaned_responses_per_request(2)
        .override_response_preallocation(1)
        .create()
    )

    request_uninit = client.loan_uninit()
    request = request_uninit.assume_init()
    _pending_response = request.send()

    active_request = server.receive()
    _response = active_request.loan_uninit()

    with pytest.raises(iox2.LoanError):
        active_request.loan_uninit()


@pytest.mark.parametrize("service_type", service_types)
def test_client_reallocation_fails_when_allocation_strategy_is_static(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = (
        service.client_builder()
        .initial_max_slice_len(8)
        .allocation_strategy(iox2.AllocationStrategy.Static)
        .create()
    )

    try:
        client.loan_slice_uninit(8)
    except iox2.LoanError:
        assert False

    with pytest.raises(iox2.LoanError):
        client.loan_slice_uninit(9)


@pytest.mark.parametrize("service_type", service_types)
def test_slice_payload_can_be_accessed(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = (
        service.client_builder()
        .initial_max_slice_len(1)
        .allocation_strategy(iox2.AllocationStrategy.Static)
        .create()
    )

    server = (
        service.server_builder()
        .initial_max_slice_len(1)
        .allocation_strategy(iox2.AllocationStrategy.Static)
        .create()
    )

    request = client.loan_slice_uninit(1)
    request.payload()[0] = 123

    pending_response = request.assume_init().send()
    assert pending_response.payload()[0] == 123

    active_request = server.receive()
    assert active_request.payload()[0] == 123

    response = active_request.loan_slice_uninit(1)
    response.payload()[0] = 45
    response.assume_init().send()

    response = pending_response.receive()
    assert response.payload()[0] == 45


@pytest.mark.parametrize("service_type", service_types)
def test_client_reallocation_works_when_allocation_strategy_is_not_static(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = (
        service.client_builder()
        .initial_max_slice_len(8)
        .allocation_strategy(iox2.AllocationStrategy.PowerOfTwo)
        .create()
    )

    try:
        client.loan_slice_uninit(12)
    except iox2.LoanError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_server_reallocation_fails_when_allocation_strategy_is_static(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = service.client_builder().create()
    server = (
        service.server_builder()
        .initial_max_slice_len(8)
        .allocation_strategy(iox2.AllocationStrategy.Static)
        .create()
    )

    _pending_response = client.send_copy(Payload(data=1))
    active_request = server.receive()

    with pytest.raises(iox2.LoanError):
        active_request.loan_slice_uninit(9)

    try:
        active_request.loan_slice_uninit(8)
    except iox2.LoanError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_server_reallocation_works_when_allocation_strategy_is_not_static(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = service.client_builder().create()
    server = (
        service.server_builder()
        .initial_max_slice_len(8)
        .allocation_strategy(iox2.AllocationStrategy.PowerOfTwo)
        .create()
    )

    _pending_response = client.send_copy(Payload(data=1))
    active_request = server.receive()

    try:
        active_request.loan_slice_uninit(12)
    except iox2.LoanError:
        assert False


@pytest.mark.parametrize("service_type", service_types)
def test_slice_type_forbids_use_of_non_slice_api(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    server = service.server_builder().create()
    client = service.client_builder().create()

    with pytest.raises(AssertionError):
        client.loan_uninit()

    request_uninit = client.loan_slice_uninit(1)
    request = request_uninit.assume_init()
    request.send()

    active_request = server.receive()

    with pytest.raises(AssertionError):
        active_request.loan_uninit()


@pytest.mark.parametrize("service_type", service_types)
def test_non_slice_type_forbids_use_of_slice_api(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    server = service.server_builder().create()
    client = service.client_builder().create()

    with pytest.raises(AssertionError):
        client.loan_slice_uninit(1)

    request_uninit = client.loan_uninit()

    with pytest.raises(AssertionError):
        request_uninit.truncate(0)

    request = request_uninit.assume_init()
    _pending_response = request.send()

    active_request = server.receive()

    with pytest.raises(AssertionError):
        active_request.loan_slice_uninit(1)

    response_uninit = active_request.loan_uninit()

    with pytest.raises(AssertionError):
        response_uninit.truncate(0)


@pytest.mark.parametrize("service_type", service_types)
def test_truncated_uninitialized_slice_request_and_response_deliver_their_first_elements(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    max_elements = 8
    truncated_elements = 3

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = service.client_builder().initial_max_slice_len(max_elements).create()
    server = service.server_builder().initial_max_slice_len(max_elements).create()

    request_uninit = client.loan_slice_uninit(max_elements)
    request_uninit.truncate(truncated_elements)
    assert request_uninit.payload().len() == truncated_elements
    for i in range(0, truncated_elements):
        request_uninit.payload()[i] = i * 25
    pending_response = request_uninit.assume_init().send()

    active_request = server.receive()
    assert active_request is not None
    assert active_request.payload().len() == truncated_elements
    for i in range(0, truncated_elements):
        assert active_request.payload()[i] == i * 25

    response_uninit = active_request.loan_slice_uninit(max_elements)
    response_uninit.truncate(truncated_elements)
    assert response_uninit.payload().len() == truncated_elements
    for i in range(0, truncated_elements):
        response_uninit.payload()[i] = i * 25
    response_uninit.assume_init().send()

    response = pending_response.receive()
    assert response is not None
    assert response.payload().len() == truncated_elements
    for i in range(0, truncated_elements):
        assert response.payload()[i] == i * 25


@pytest.mark.parametrize("service_type", service_types)
def test_truncated_initialized_slice_request_and_response_deliver_their_first_elements(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    max_elements = 8
    truncated_elements = 3

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = service.client_builder().initial_max_slice_len(max_elements).create()
    server = service.server_builder().initial_max_slice_len(max_elements).create()

    request_uninit = client.loan_slice_uninit(max_elements)
    for i in range(0, max_elements):
        request_uninit.payload()[i] = i * 25
    request = request_uninit.assume_init()
    request.truncate(truncated_elements)
    assert request.payload().len() == truncated_elements
    pending_response = request.send()

    active_request = server.receive()
    assert active_request is not None
    assert active_request.payload().len() == truncated_elements
    for i in range(0, truncated_elements):
        assert active_request.payload()[i] == i * 25

    response_uninit = active_request.loan_slice_uninit(max_elements)
    for i in range(0, max_elements):
        response_uninit.payload()[i] = i * 25
    response = response_uninit.assume_init()
    response.truncate(truncated_elements)
    assert response.payload().len() == truncated_elements
    response.send()

    received_response = pending_response.receive()
    assert received_response is not None
    assert received_response.payload().len() == truncated_elements
    for i in range(0, truncated_elements):
        assert received_response.payload()[i] == i * 25


@pytest.mark.parametrize("service_type", service_types)
def test_truncating_a_slice_request_or_response_never_grows_it(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)
    max_elements = 8
    truncated_elements = 3

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = service.client_builder().initial_max_slice_len(max_elements).create()
    server = service.server_builder().initial_max_slice_len(max_elements).create()

    request_uninit = client.loan_slice_uninit(max_elements)
    request_uninit.truncate(max_elements + 1)
    assert request_uninit.payload().len() == max_elements
    request_uninit.truncate(truncated_elements)
    request_uninit.truncate(max_elements)
    assert request_uninit.payload().len() == truncated_elements
    _pending_response = request_uninit.assume_init().send()

    active_request = server.receive()
    assert active_request is not None
    response_uninit = active_request.loan_slice_uninit(max_elements)
    response_uninit.truncate(max_elements + 1)
    assert response_uninit.payload().len() == max_elements
    response_uninit.truncate(truncated_elements)
    response_uninit.truncate(max_elements)
    assert response_uninit.payload().len() == truncated_elements


@pytest.mark.parametrize("service_type", service_types)
def test_client_can_request_graceful_disconnect(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    client = service.client_builder().create()
    server = service.server_builder().create()

    pending_response = client.send_copy(Payload(data=0))
    active_request = server.receive()

    assert pending_response.is_connected is True
    assert active_request.is_connected is True
    assert active_request.has_disconnect_hint is False

    pending_response.set_disconnect_hint()

    assert pending_response.is_connected is True
    assert active_request.is_connected is True
    assert active_request.has_disconnect_hint is True

    pending_response.delete()

    assert active_request.is_connected is False
    assert active_request.has_disconnect_hint is False


@pytest.mark.parametrize("service_type", service_types)
def test_client_can_decrease_max_active_requests(
    service_type: iox2.ServiceType,
) -> None:
    MAX_ACTIVE_REQUESTS = 13
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(Payload, Payload)
        .max_active_requests_per_client(MAX_ACTIVE_REQUESTS)
        .create()
    )

    for i in range(1, MAX_ACTIVE_REQUESTS):
        client1 = service.client_builder().create()
        client2 = service.client_builder().max_active_requests(i).create()

        assert client1.max_active_requests == MAX_ACTIVE_REQUESTS
        assert client2.max_active_requests == i

        pending_responses_client1 = []
        for j in range(0, MAX_ACTIVE_REQUESTS):
            pending_responses_client1.append(client1.send_copy(Payload(data=j)))

        pending_responses_client2 = []
        for j in range(0, i):
            pending_responses_client2.append(client2.send_copy(Payload(data=j)))

        with pytest.raises(iox2.RequestSendError):
            client2.send_copy(Payload(data=0))


@pytest.mark.parametrize("service_type", service_types)
def test_communication_works_when_client_sets_max_active_requests(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    client = service.client_builder().max_active_requests(1).create()
    server = service.server_builder().create()

    pending_response = client.send_copy(Payload(data=0))

    active_request = server.receive()
    active_request.send_copy(Payload(data=1))

    response = pending_response.receive()
    assert response.payload().contents.data == 1


@pytest.mark.parametrize("service_type", service_types)
def test_port_names_can_be_set(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name).request_response(Payload, Payload).create()
    )

    client_name = iox2.PortName.new("bruce")
    server_name = iox2.PortName.new("alfred")

    client = service.client_builder().name(client_name).create()
    server = service.server_builder().name(server_name).create()

    assert client.name == client_name
    assert server.name == server_name


@pytest.mark.parametrize("service_type", service_types)
def test_slice_payload_is_writable_until_it_is_sent(
    service_type: iox2.ServiceType,
) -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(service_type)

    service_name = iox2.testing.generate_service_name()
    service = (
        node.service_builder(service_name)
        .request_response(iox2.Slice[ctypes.c_uint8], iox2.Slice[ctypes.c_uint8])
        .create()
    )

    client = service.client_builder().initial_max_slice_len(2).create()
    server = service.server_builder().initial_max_slice_len(2).create()

    request_uninit = client.loan_slice_uninit(2)
    request_uninit.payload().as_memory_view().cast("B")[0] = 12
    request = request_uninit.assume_init()
    request.payload().as_memory_view().cast("B")[1] = 34
    pending_response = request.send()

    active_request = server.receive()
    assert active_request is not None

    response_uninit = active_request.loan_slice_uninit(2)
    response_uninit.payload().as_memory_view().cast("B")[0] = 56
    response_mut = response_uninit.assume_init()
    response_mut.payload().as_memory_view().cast("B")[1] = 78
    response_mut.send()

    response = pending_response.receive()
    assert response is not None

    for sut, expected in [
        (pending_response, [12, 34]),
        (active_request, [12, 34]),
        (response, [56, 78]),
    ]:
        view = sut.payload().as_memory_view().cast("B")
        assert view.readonly
        with pytest.raises(TypeError):
            view[0] = 1
        with pytest.raises(TypeError):
            sut.payload()[0] = 1
        assert view.tolist() == expected
