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

#include "iox2/node.hpp"
#include "iox2/service_type.hpp"
#include "iox2/user_trigger.hpp"
#include "iox2/waitset.hpp"
#include "test.hpp"

#include <thread>

namespace {
using namespace iox2;

template <typename T>
struct UserTriggerTest : public ::testing::Test {
    static constexpr ServiceType TYPE = T::TYPE;

    UserTriggerTest()
        : node { NodeBuilder().create<TYPE>().value() } {
    }

    // NOLINTBEGIN(misc-non-private-member-variables-in-classes), come on, its a test
    Node<TYPE> node;
    // NOLINTEND(misc-non-private-member-variables-in-classes)
};

TYPED_TEST_SUITE(UserTriggerTest, iox2_testing::ServiceTypes, );

TYPED_TEST(UserTriggerTest, create_works) {
    auto sut = this->node.create_user_trigger();

    ASSERT_THAT(sut.has_value(), Eq(true));
}

TYPED_TEST(UserTriggerTest, reset_after_notify_returns_true) {
    auto sut = this->node.create_user_trigger().value();

    ASSERT_THAT(sut.notify().has_value(), Eq(true));
    ASSERT_THAT(sut.reset().value(), Eq(true));
}

TYPED_TEST(UserTriggerTest, reset_without_notify_returns_false) {
    auto sut = this->node.create_user_trigger().value();

    ASSERT_THAT(sut.reset().value(), Eq(false));
}

TYPED_TEST(UserTriggerTest, notifications_before_a_reset_are_reported_once) {
    auto sut = this->node.create_user_trigger().value();

    ASSERT_THAT(sut.notify().has_value(), Eq(true));
    ASSERT_THAT(sut.notify().has_value(), Eq(true));
    ASSERT_THAT(sut.reset().value(), Eq(true));
    ASSERT_THAT(sut.reset().value(), Eq(false));
}

TYPED_TEST(UserTriggerTest, user_trigger_can_be_moved) {
    auto user_trigger = this->node.create_user_trigger().value();
    auto sut = this->node.create_user_trigger().value();
    sut = std::move(user_trigger);

    ASSERT_THAT(sut.notify().has_value(), Eq(true));
    ASSERT_THAT(sut.reset().value(), Eq(true));
}

TYPED_TEST(UserTriggerTest, notification_from_another_thread_wakes_up_blocked_waitset) {
    auto sut = this->node.create_user_trigger().value();
    auto waitset = this->node.waitset_builder().create().value();
    auto guard = waitset.attach_notification(sut).value();

    std::thread notifier_thread([&]() -> auto { EXPECT_THAT(sut.notify().has_value(), Eq(true)); });

    auto woken_up_by_sut = false;
    auto result = waitset.wait_and_process_once([&](auto attachment_id) -> auto {
        woken_up_by_sut = attachment_id.has_event_from(guard);
        return CallbackProgression::Continue;
    });
    notifier_thread.join();

    ASSERT_THAT(result.value(), Eq(WaitSetRunResult::AllEventsHandled));
    ASSERT_THAT(woken_up_by_sut, Eq(true));
    ASSERT_THAT(sut.reset().value(), Eq(true));
}
} // namespace
