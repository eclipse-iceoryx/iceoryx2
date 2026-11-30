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

import threading

import iceoryx2 as iox2
import pytest

service_types = [iox2.ServiceType.Ipc, iox2.ServiceType.Local]


@pytest.mark.parametrize("service_type", service_types)
def test_create_user_trigger_works(
    service_type: iox2.ServiceType,
) -> None:
    node = iox2.NodeBuilder.new().create(service_type)
    sut = node.create_user_trigger()
    assert isinstance(sut, iox2.UserTrigger)


@pytest.mark.parametrize("service_type", service_types)
def test_reset_after_notify_returns_true(
    service_type: iox2.ServiceType,
) -> None:
    node = iox2.NodeBuilder.new().create(service_type)
    sut = node.create_user_trigger()

    sut.notify()

    assert sut.reset()


@pytest.mark.parametrize("service_type", service_types)
def test_reset_without_notify_returns_false(
    service_type: iox2.ServiceType,
) -> None:
    node = iox2.NodeBuilder.new().create(service_type)
    sut = node.create_user_trigger()

    assert not sut.reset()


@pytest.mark.parametrize("service_type", service_types)
def test_reset_consumes_all_notifications(
    service_type: iox2.ServiceType,
) -> None:
    node = iox2.NodeBuilder.new().create(service_type)
    sut = node.create_user_trigger()

    sut.notify()
    sut.notify()

    assert sut.reset()
    assert not sut.reset()


@pytest.mark.parametrize("service_type", service_types)
def test_notify_from_another_thread_wakes_up_waitset(
    service_type: iox2.ServiceType,
) -> None:
    node = iox2.NodeBuilder.new().create(service_type)
    sut = node.create_user_trigger()
    waitset = node.waitset_builder().create()
    guard = waitset.attach_notification_user_trigger(sut)

    notifier = threading.Thread(target=sut.notify)
    notifier.start()
    triggers, result = waitset.wait_and_process()
    notifier.join()

    assert len(triggers) == 1
    assert triggers[0].has_event_from(guard)
    assert result == iox2.WaitSetRunResult.AllEventsHandled
    assert sut.reset()

    iox2.WaitSetGuard.delete(guard)
    iox2.WaitSet.delete(waitset)


@pytest.mark.parametrize(
    "trigger_service_type, waitset_service_type",
    [
        (iox2.ServiceType.Ipc, iox2.ServiceType.Local),
        (iox2.ServiceType.Local, iox2.ServiceType.Ipc),
    ],
)
def test_attaching_user_trigger_with_wrong_service_type_fails(
    trigger_service_type: iox2.ServiceType,
    waitset_service_type: iox2.ServiceType,
) -> None:
    trigger_node = iox2.NodeBuilder.new().create(trigger_service_type)
    waitset_node = iox2.NodeBuilder.new().create(waitset_service_type)
    sut = trigger_node.create_user_trigger()
    waitset = waitset_node.waitset_builder().create()

    with pytest.raises(iox2.WaitSetAttachmentError):
        waitset.attach_notification_user_trigger(sut)

    iox2.WaitSet.delete(waitset)
