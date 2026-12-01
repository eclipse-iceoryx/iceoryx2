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

#include "iox2/iceoryx2.hpp"

#include <atomic>
#include <chrono>
#include <iostream>
#include <thread>

constexpr iox2::bb::Duration CYCLE_TIME = iox2::bb::Duration::from_secs(1);

auto main() -> int {
    using namespace iox2;
    set_log_level_from_env_or(LogLevel::Info);

    auto node = NodeBuilder().create<ServiceType::Ipc>().value();
    auto waitset = node.waitset_builder().create().value();

    auto user_trigger = node.create_user_trigger().value();
    auto guard = waitset.attach_notification(user_trigger).value();

    std::atomic<bool> keep_running { true };
    auto notifier_thread = std::thread([&]() -> auto {
        while (keep_running.load()) {
            std::this_thread::sleep_for(std::chrono::milliseconds(CYCLE_TIME.as_millis()));
            user_trigger.notify().value();
        }
    });

    auto on_event = [&](WaitSetAttachmentId<ServiceType::Ipc> attachment_id) -> auto {
        if (attachment_id.has_event_from(guard) && user_trigger.reset().value()) {
            std::cout << "WaitSet woken up by the user trigger" << std::endl;
        }

        return CallbackProgression::Continue;
    };

    waitset.wait_and_process(on_event).value();

    keep_running.store(false);
    notifier_thread.join();

    std::cout << "exit" << std::endl;

    return 0;
}
