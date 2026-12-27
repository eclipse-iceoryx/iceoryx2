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

"""User trigger example."""

import threading

import iceoryx2 as iox2

cycle_time = iox2.Duration.from_secs(1)

iox2.set_log_level_from_env_or(iox2.LogLevel.Info)
node = iox2.NodeBuilder.new().create(iox2.ServiceType.Ipc)
waitset = node.waitset_builder().create()

user_trigger = node.create_user_trigger()
guard = waitset.attach_notification_user_trigger(user_trigger)

stop_event = threading.Event()


def notify_cyclically():
    """Notifies the user trigger once per cycle until the stop event is set."""
    while not stop_event.wait(cycle_time.as_secs()):
        user_trigger.notify()


thread = threading.Thread(target=notify_cyclically)
thread.start()

try:
    while True:
        notifications, result = waitset.wait_and_process()
        if result in (
            iox2.WaitSetRunResult.TerminationRequest,
            iox2.WaitSetRunResult.Interrupt,
        ):
            break

        for attachment in notifications:
            if attachment.has_event_from(guard) and user_trigger.reset():
                print("WaitSet woken up by the user trigger")

except iox2.WaitSetRunError:
    print("exception raised")

finally:
    stop_event.set()
    thread.join()

print("exit")
