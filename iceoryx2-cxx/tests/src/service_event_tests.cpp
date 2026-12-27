// Copyright (c) 2024 Contributors to the Eclipse Foundation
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

#include "iox2/bb/optional.hpp"
#include "iox2/node.hpp"
#include "iox2/node_name.hpp"
#include "iox2/service.hpp"
#include "iox2/testing.hpp"

#include "test.hpp"

#include <chrono>
#include <cstdlib>
#include <gtest/gtest.h>
#include <utility>
#include <vector>

namespace {
using namespace iox2;

constexpr iox2::bb::Duration TIMEOUT = iox2::bb::Duration::from_millis(50);

template <typename T>
struct ServiceEventTest : public ::testing::Test {
    static constexpr ServiceType TYPE = T::TYPE;
};

template <ServiceType S>
struct ServiceEventTestFixture {
    ServiceEventTestFixture()
        : service_name { iox2::testing::generate_service_name() }
        , node { NodeBuilder().create<S>().value() }
        , service { node.service_builder(service_name).event().create().value() }
        , notifier { service.notifier_builder().create().value() }
        , listener { service.listener_builder().create().value() }
        , event_id_1 { EventId(event_id_counter.fetch_add(1)) }
        , event_id_2 { EventId(event_id_counter.fetch_add(1)) } {
    }

    static std::atomic<size_t> event_id_counter;
    //NOLINTBEGIN(misc-non-private-member-variables-in-classes), required for tests
    ServiceName service_name;
    Node<S> node;
    PortFactoryEvent<S> service;
    Notifier<S> notifier;
    Listener<S> listener;
    EventId event_id_1;
    EventId event_id_2;
    //NOLINTEND(misc-non-private-member-variables-in-classes)
};

template <ServiceType S>
std::atomic<size_t> ServiceEventTestFixture<S>::event_id_counter { 0 };

TYPED_TEST_SUITE(ServiceEventTest, iox2_testing::ServiceTypes, );

TYPED_TEST(ServiceEventTest, created_service_does_exist) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    {
        auto sut = node.service_builder(service_name).event().create().value();

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());
    }

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());
}

TYPED_TEST(ServiceEventTest, creating_existing_service_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().create().value();

    auto sut_2 = node.service_builder(service_name).event().create();
    ASSERT_FALSE(sut_2.has_value());
    ASSERT_THAT(sut_2.error(), Eq(EventCreateError::AlreadyExists));
}

TYPED_TEST(ServiceEventTest, service_settings_are_applied) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_NOTIFIERS = 5;
    constexpr uint64_t NUMBER_OF_LISTENERS = 7;
    constexpr uint64_t NUMBER_OF_NODES = 8;
    constexpr uint64_t MAX_EVENT_ID_VALUE = 9;
    const auto create_event_id = EventId(6);
    const auto dropped_event_id = EventId(7);
    const auto dead_event_id = EventId(8);

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name)
                   .event()
                   .max_notifiers(NUMBER_OF_NOTIFIERS)
                   .max_listeners(NUMBER_OF_LISTENERS)
                   .max_nodes(NUMBER_OF_NODES)
                   .event_id_max_value(MAX_EVENT_ID_VALUE)
                   .notifier_created_event(create_event_id)
                   .notifier_dropped_event(dropped_event_id)
                   .notifier_dead_event(dead_event_id)
                   .create()
                   .value();

    auto static_config = sut.static_config();

    ASSERT_THAT(static_config.max_notifiers(), Eq(NUMBER_OF_NOTIFIERS));
    ASSERT_THAT(static_config.max_listeners(), Eq(NUMBER_OF_LISTENERS));
    ASSERT_THAT(static_config.max_nodes(), Eq(NUMBER_OF_NODES));
    ASSERT_THAT(static_config.event_id_max_value(), Eq(MAX_EVENT_ID_VALUE));
    ASSERT_THAT(static_config.notifier_created_event(), Eq(bb::Optional<EventId>(create_event_id)));
    ASSERT_THAT(static_config.notifier_dropped_event(), Eq(bb::Optional<EventId>(dropped_event_id)));
    ASSERT_THAT(static_config.notifier_dead_event(), Eq(bb::Optional<EventId>(dead_event_id)));
}

TYPED_TEST(ServiceEventTest, open_fails_with_incompatible_max_notifiers_requirements) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_NOTIFIERS = 5;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_notifiers(NUMBER_OF_NOTIFIERS).create().value();
    auto sut_fail = node.service_builder(service_name).event().max_notifiers(NUMBER_OF_NOTIFIERS + 1).open();

    ASSERT_FALSE(sut_fail.has_value());
    ASSERT_THAT(sut_fail.error(), Eq(EventOpenError::DoesNotSupportRequestedAmountOfNotifiers));
}

TYPED_TEST(ServiceEventTest, open_fails_with_incompatible_max_listeners_requirements) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_LISTENERS = 7;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_listeners(NUMBER_OF_LISTENERS).create().value();
    auto sut_fail = node.service_builder(service_name).event().max_listeners(NUMBER_OF_LISTENERS + 1).open();

    ASSERT_FALSE(sut_fail.has_value());
    ASSERT_THAT(sut_fail.error(), Eq(EventOpenError::DoesNotSupportRequestedAmountOfListeners));
}

TYPED_TEST(ServiceEventTest, open_or_create_service_does_exist) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    {
        auto sut = bb::Optional<PortFactoryEvent<SERVICE_TYPE>>(
            node.service_builder(service_name).event().open_or_create().value());

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());

        auto sut_2 = bb::Optional<PortFactoryEvent<SERVICE_TYPE>>(
            node.service_builder(service_name).event().open_or_create().value());

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());

        sut.reset();

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());

        sut_2.reset();
    }

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());
}

TYPED_TEST(ServiceEventTest, opening_non_existing_service_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().open();
    ASSERT_FALSE(sut.has_value());
    ASSERT_THAT(sut.error(), Eq(EventOpenError::DoesNotExist));
}

TYPED_TEST(ServiceEventTest, opening_existing_service_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).event().create();
    auto sut = node.service_builder(service_name).event().open();
    ASSERT_TRUE(sut.has_value());
}

TYPED_TEST(ServiceEventTest, service_name_is_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().create().value();

    auto sut_service_name = sut.name();
    ASSERT_THAT(service_name.to_string(), Eq(sut_service_name.to_string()));
}

TYPED_TEST(ServiceEventTest, notifier_emits_create_and_drop_events) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto create_event_id = EventId(21);
    const auto dropped_event_id = EventId(31);

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .event()
                       .notifier_created_event(create_event_id)
                       .notifier_dropped_event(dropped_event_id)
                       .create()
                       .value();

    auto listener = service.listener_builder().create().value();

    {
        auto notifier = service.notifier_builder().create();

        uint64_t counter = 0;
        listener
            .try_wait([&](auto event) -> auto {
                EXPECT_THAT(event.id(), Eq(create_event_id));
                counter += event.count();
            })
            .value();
        ASSERT_THAT(counter, Eq(1));
    }

    uint64_t counter = 0;
    listener
        .try_wait([&](auto event) -> auto {
            EXPECT_THAT(event.id(), Eq(dropped_event_id));
            counter += event.count();
        })
        .value();
    ASSERT_THAT(counter, Eq(1));
}


TYPED_TEST(ServiceEventTest, notification_is_received_with_try_wait) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();

    fixture.notifier.notify().value();

    auto number_of_notifications = fixture.listener
                                       .try_wait([](auto event) -> void {
                                           ASSERT_THAT(event.id(), Eq(EventId(0)));
                                           ASSERT_THAT(event.count(), Eq(1));
                                       })
                                       .value();
    ASSERT_THAT(number_of_notifications, Eq(1));
}

TYPED_TEST(ServiceEventTest, notification_with_custom_event_id_is_received_with_try_wait) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();

    fixture.notifier.notify_with_custom_event_id(fixture.event_id_1).value();

    auto number_of_notifications = fixture.listener
                                       .try_wait([&](auto event) -> void {
                                           ASSERT_THAT(event.id(), Eq(fixture.event_id_1));
                                           ASSERT_THAT(event.count(), Eq(1));
                                       })
                                       .value();
    ASSERT_THAT(number_of_notifications, Eq(1));
}

TYPED_TEST(ServiceEventTest, notification_is_received_with_timed_wait) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();

    fixture.notifier.notify_with_custom_event_id(fixture.event_id_1).value();

    auto number_of_notifications = fixture.listener
                                       .timed_wait(
                                           [&](auto event) -> void {
                                               ASSERT_THAT(event.id(), Eq(fixture.event_id_1));
                                               ASSERT_THAT(event.count(), Eq(1));
                                           },
                                           TIMEOUT)
                                       .value();
    ASSERT_THAT(number_of_notifications, Eq(1));
}

TYPED_TEST(ServiceEventTest, notification_is_received_with_blocking_wait) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();

    fixture.notifier.notify_with_custom_event_id(fixture.event_id_1).value();

    auto number_of_notifications = fixture.listener
                                       .blocking_wait([&](auto event) -> void {
                                           ASSERT_THAT(event.id(), Eq(fixture.event_id_1));
                                           ASSERT_THAT(event.count(), Eq(1));
                                       })
                                       .value();
    ASSERT_THAT(number_of_notifications, Eq(1));
}

TYPED_TEST(ServiceEventTest, timed_wait_does_not_deadlock) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();

    fixture.listener.timed_wait([](auto) -> auto { }, TIMEOUT).value();
}

// false positive caused by ASSERT_* macro expansion
// NOLINTBEGIN(readability-function-cognitive-complexity)
TYPED_TEST(ServiceEventTest, service_can_be_opened_when_there_is_a_notifier) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto event_id = EventId(54);
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut =
        bb::Optional<PortFactoryEvent<SERVICE_TYPE>>(node.service_builder(service_name).event().create().value());
    auto listener = bb::Optional<Listener<SERVICE_TYPE>>(sut->listener_builder().create().value());
    auto notifier = bb::Optional<Notifier<SERVICE_TYPE>>(sut->notifier_builder().create().value());

    sut.reset();
    {
        auto temp_sut = node.service_builder(service_name).event().open();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
    {
        auto temp_sut = node.service_builder(service_name).event().create();
        ASSERT_THAT(temp_sut.error(), Eq(EventCreateError::AlreadyExists));
    }
    listener.reset();

    sut = bb::Optional<PortFactoryEvent<SERVICE_TYPE>>(node.service_builder(service_name).event().open().value());
    listener = bb::Optional<Listener<SERVICE_TYPE>>(sut->listener_builder().create().value());
    notifier->notify_with_custom_event_id(event_id).value();
    auto number_of_notifications =
        listener->try_wait([&](auto event) -> void { ASSERT_THAT(event.id(), Eq(event_id)); }).value();
    ASSERT_THAT(number_of_notifications, Eq(1));

    listener.reset();
    sut.reset();
    notifier.reset();

    {
        auto temp_sut = node.service_builder(service_name).event().open();
        ASSERT_THAT(temp_sut.error(), Eq(EventOpenError::DoesNotExist));
    }
    {
        auto temp_sut = node.service_builder(service_name).event().create();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
}
// NOLINTEND(readability-function-cognitive-complexity)

// false positive caused by ASSERT_* macro expansion
// NOLINTBEGIN(readability-function-cognitive-complexity)
TYPED_TEST(ServiceEventTest, service_can_be_opened_when_there_is_a_listener) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto event_id = EventId(24);
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut =
        bb::Optional<PortFactoryEvent<SERVICE_TYPE>>(node.service_builder(service_name).event().create().value());
    auto listener = bb::Optional<Listener<SERVICE_TYPE>>(sut->listener_builder().create().value());
    auto notifier = bb::Optional<Notifier<SERVICE_TYPE>>(sut->notifier_builder().create().value());

    sut.reset();
    {
        auto temp_sut = node.service_builder(service_name).event().open();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
    {
        auto temp_sut = node.service_builder(service_name).event().create();
        ASSERT_THAT(temp_sut.error(), Eq(EventCreateError::AlreadyExists));
    }
    notifier.reset();

    sut = bb::Optional<PortFactoryEvent<SERVICE_TYPE>>(node.service_builder(service_name).event().open().value());
    notifier = bb::Optional<Notifier<SERVICE_TYPE>>(sut->notifier_builder().create().value());
    notifier->notify_with_custom_event_id(event_id).value();
    auto notification = listener->try_wait([&](auto event) -> void { ASSERT_THAT(event.id(), Eq(event_id)); }).value();
    ASSERT_THAT(notification, Eq(1));

    notifier.reset();
    sut.reset();
    listener.reset();

    {
        auto temp_sut = node.service_builder(service_name).event().open();
        ASSERT_THAT(temp_sut.error(), Eq(EventOpenError::DoesNotExist));
    }
    {
        auto temp_sut = node.service_builder(service_name).event().create();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
}
// NOLINTEND(readability-function-cognitive-complexity)

TYPED_TEST(ServiceEventTest, create_with_attributes_sets_attributes) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto key = *Attribute::Key::from_utf8("want to make your machine run faster:");
    auto value = *Attribute::Value::from_utf8("sudo rm -rf /");
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto attribute_specifier = AttributeSpecifier();
    attribute_specifier.define(key, value).value();
    auto service_create =
        node.service_builder(service_name).event().create_with_attributes(attribute_specifier).value();

    auto service_open = node.service_builder(service_name).event().open().value();


    auto attributes_create = service_create.attributes();
    auto attributes_open = service_open.attributes();

    // NOLINTBEGIN(cppcoreguidelines-pro-bounds-avoid-unchecked-container-access) indices are checked

    ASSERT_THAT(attributes_create.number_of_attributes(), Eq(1));
    ASSERT_THAT(attributes_create[0].key(), Eq(key));
    ASSERT_THAT(attributes_create[0].value(), Eq(value));

    ASSERT_THAT(attributes_open.number_of_attributes(), Eq(1));
    ASSERT_THAT(attributes_open[0].key(), Eq(key));
    ASSERT_THAT(attributes_open[0].value(), Eq(value));

    // NOLINTEND(cppcoreguidelines-pro-bounds-avoid-unchecked-container-access)
}

TYPED_TEST(ServiceEventTest, open_fails_when_attributes_are_incompatible) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto key = *Attribute::Key::from_utf8("whats hypnotoad doing these days?");
    auto value = *Attribute::Value::from_utf8("eating hypnoflies?");
    auto missing_key = *Attribute::Key::from_utf8("no he is singing a song!");
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto attribute_verifier = AttributeVerifier();
    attribute_verifier.require(key, value).value();
    auto service_create =
        node.service_builder(service_name).event().open_or_create_with_attributes(attribute_verifier).value();

    attribute_verifier.require_key(missing_key).value();
    auto service_open_or_create =
        node.service_builder(service_name).event().open_or_create_with_attributes(attribute_verifier);

    ASSERT_THAT(service_open_or_create.has_value(), Eq(false));
    ASSERT_THAT(service_open_or_create.error(), Eq(EventOpenOrCreateError::OpenIncompatibleAttributes));

    auto service_open = node.service_builder(service_name).event().open_with_attributes(attribute_verifier);

    ASSERT_THAT(service_open.has_value(), Eq(false));
    ASSERT_THAT(service_open.error(), Eq(EventOpenError::IncompatibleAttributes));
}

TYPED_TEST(ServiceEventTest, deadline_can_be_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    using iox2::bb::Duration;
    constexpr Duration DEADLINE = Duration::from_millis(9281);
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    Config config;
    config.defaults().event().set_deadline(bb::NULLOPT);
    auto node = NodeBuilder().config(config).create<SERVICE_TYPE>().value();

    auto service_create = node.service_builder(service_name).event().deadline(DEADLINE).create().value();
    auto listener_create = service_create.listener_builder().create().value();
    auto notifier_create = service_create.notifier_builder().create().value();

    auto service_open = node.service_builder(service_name).event().open().value();
    auto listener_open = service_open.listener_builder().create().value();
    auto notifier_open = service_open.notifier_builder().create().value();

    const auto deadline = bb::Optional<Duration>(DEADLINE);
    ASSERT_EQ(service_create.static_config().deadline(), deadline);
    ASSERT_EQ(service_open.static_config().deadline(), deadline);
    ASSERT_EQ(listener_create.deadline(), deadline);
    ASSERT_EQ(listener_open.deadline(), deadline);
    ASSERT_EQ(notifier_create.deadline(), deadline);
    ASSERT_EQ(notifier_open.deadline(), deadline);
}

TYPED_TEST(ServiceEventTest, deadline_can_be_disabled) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    using iox2::bb::Duration;
    constexpr Duration DEADLINE = Duration::from_millis(9281);
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    Config config;
    config.defaults().event().set_deadline(bb::Optional<Duration>(DEADLINE));
    auto node = NodeBuilder().config(config).create<SERVICE_TYPE>().value();

    auto service_create = node.service_builder(service_name).event().disable_deadline().create().value();
    auto listener_create = service_create.listener_builder().create().value();
    auto notifier_create = service_create.notifier_builder().create().value();

    auto service_open = node.service_builder(service_name).event().open().value();
    auto listener_open = service_open.listener_builder().create().value();
    auto notifier_open = service_open.notifier_builder().create().value();

    ASSERT_THAT(service_create.static_config().deadline(), Eq(bb::NULLOPT));
    ASSERT_THAT(service_open.static_config().deadline(), Eq(bb::NULLOPT));
    ASSERT_THAT(listener_create.deadline(), Eq(bb::NULLOPT));
    ASSERT_THAT(listener_open.deadline(), Eq(bb::NULLOPT));
    ASSERT_THAT(notifier_create.deadline(), Eq(bb::NULLOPT));
    ASSERT_THAT(notifier_open.deadline(), Eq(bb::NULLOPT));
}

TYPED_TEST(ServiceEventTest, notifier_is_informed_when_deadline_was_missed) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr iox2::bb::Duration DEADLINE = iox2::bb::Duration::from_nanos(1);
    constexpr uint64_t TIMEOUT = 10;
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    auto service_create = node.service_builder(service_name).event().deadline(DEADLINE).create().value();
    auto listener = service_create.listener_builder().create().value();
    auto notifier_create = service_create.notifier_builder().create().value();

    auto service_open = node.service_builder(service_name).event().open().value();
    auto notifier_open = service_open.notifier_builder().create().value();

    std::this_thread::sleep_for(std::chrono::milliseconds(TIMEOUT));
    auto result = notifier_create.notify();
    ASSERT_THAT(result.has_value(), Eq(false));
    ASSERT_THAT(result.error(), Eq(NotifierNotifyError::MissedDeadline));
    ASSERT_THAT(listener.try_wait([](auto) -> void { }).value(), Eq(1));

    std::this_thread::sleep_for(std::chrono::milliseconds(TIMEOUT));
    result = notifier_open.notify();
    ASSERT_THAT(result.has_value(), Eq(false));
    ASSERT_THAT(result.error(), Eq(NotifierNotifyError::MissedDeadline));
    ASSERT_THAT(listener.try_wait([](auto) -> void { }).value(), Eq(1));
}

TYPED_TEST(ServiceEventTest, when_deadline_is_not_missed_notification_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr iox2::bb::Duration DEADLINE = iox2::bb::Duration::from_secs(3600);
    constexpr uint64_t TIMEOUT = 10;
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    auto service_create = node.service_builder(service_name).event().deadline(DEADLINE).create().value();
    auto listener = service_create.listener_builder().create().value();
    auto notifier_create = service_create.notifier_builder().create().value();

    auto service_open = node.service_builder(service_name).event().open().value();
    auto notifier_open = service_open.notifier_builder().create().value();

    std::this_thread::sleep_for(std::chrono::milliseconds(TIMEOUT));
    auto result = notifier_create.notify();
    ASSERT_THAT(result.has_value(), Eq(true));
    ASSERT_THAT(listener.try_wait([](auto) -> void { }).value(), Eq(1));

    std::this_thread::sleep_for(std::chrono::milliseconds(TIMEOUT));
    result = notifier_open.notify();
    ASSERT_THAT(result.has_value(), Eq(true));
    ASSERT_THAT(listener.try_wait([](auto) -> void { }).value(), Eq(1));
}

TYPED_TEST(ServiceEventTest, number_of_listener_notifier_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    auto service = node.service_builder(service_name).event().create().value();

    ASSERT_THAT(service.dynamic_config().number_of_listeners(), Eq(0));
    ASSERT_THAT(service.dynamic_config().number_of_notifiers(), Eq(0));
    {
        auto listener = service.listener_builder().create().value();
        ASSERT_THAT(service.dynamic_config().number_of_listeners(), Eq(1));
        ASSERT_THAT(service.dynamic_config().number_of_notifiers(), Eq(0));

        auto notifier = service.notifier_builder().create().value();
        ASSERT_THAT(service.dynamic_config().number_of_listeners(), Eq(1));
        ASSERT_THAT(service.dynamic_config().number_of_notifiers(), Eq(1));
    }
    ASSERT_THAT(service.dynamic_config().number_of_listeners(), Eq(0));
    ASSERT_THAT(service.dynamic_config().number_of_notifiers(), Eq(0));
}

TYPED_TEST(ServiceEventTest, service_hash_is_unique_per_service) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name_1 = iox2::testing::generate_service_name();
    const auto service_name_2 = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    auto service_1_create = node.service_builder(service_name_1).event().create().value();
    auto service_1_open = node.service_builder(service_name_1).event().open().value();
    auto service_2 = node.service_builder(service_name_2).event().create().value();

    ASSERT_THAT(service_1_create.service_hash().c_str(), StrEq(service_1_open.service_hash().c_str()));
    ASSERT_THAT(service_1_create.service_hash().c_str(), Not(StrEq(service_2.service_hash().c_str())));
}

//NOLINTBEGIN(readability-function-cognitive-complexity), false positive caused by ASSERT_THAT
TYPED_TEST(ServiceEventTest, list_service_nodes_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto node_name_1 = NodeName::create("Nala and The HypnoToad").value();
    const auto node_name_2 = NodeName::create("Can they be friends?").value();
    const auto service_name = iox2::testing::generate_service_name();

    auto node_1 = NodeBuilder().name(node_name_1).create<SERVICE_TYPE>().value();
    auto node_2 = NodeBuilder().name(node_name_2).create<SERVICE_TYPE>().value();

    auto sut_1 = node_1.service_builder(service_name).event().create().value();
    auto sut_2 = node_2.service_builder(service_name).event().open().value();

    auto counter = 0;
    auto verify_node = [&](const AliveNodeView<SERVICE_TYPE>& node_view) -> auto {
        counter++;
        if (node_view.id() == node_1.id()) {
            ASSERT_THAT(node_view.details()->name().to_string().unchecked_access().c_str(),
                        StrEq(node_1.name().to_string().unchecked_access().c_str()));
        } else {
            ASSERT_THAT(node_view.details()->name().to_string().unchecked_access().c_str(),
                        StrEq(node_2.name().to_string().unchecked_access().c_str()));
        }
    };

    auto result = sut_1.nodes([&](auto node_state) -> CallbackProgression {
        node_state.alive(verify_node);

        node_state.dead([](const auto&) -> auto { ASSERT_TRUE(false); });
        node_state.inaccessible([](const auto&) -> auto { ASSERT_TRUE(false); });
        node_state.undefined([](const auto&) -> auto { ASSERT_TRUE(false); });

        return CallbackProgression::Continue;
    });

    ASSERT_THAT(result.has_value(), Eq(true));
    ASSERT_THAT(counter, Eq(2));
}
//NOLINTEND(readability-function-cognitive-complexity)

TYPED_TEST(ServiceEventTest, listing_all_notifiers_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_NOTIFIERS = 16;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_notifiers(NUMBER_OF_NOTIFIERS).create().value();

    std::vector<iox2::Notifier<SERVICE_TYPE>> notifiers;
    notifiers.reserve(NUMBER_OF_NOTIFIERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_NOTIFIERS; ++idx) {
        notifiers.push_back(sut.notifier_builder().create().value());
    }

    std::vector<UniqueNotifierId> notifier_ids;
    notifier_ids.reserve(NUMBER_OF_NOTIFIERS);
    sut.dynamic_config().list_notifiers([&](auto notifier_details_view) -> auto {
        notifier_ids.push_back(notifier_details_view.notifier_id());
        return CallbackProgression::Continue;
    });

    ASSERT_THAT(notifier_ids.size(), Eq(NUMBER_OF_NOTIFIERS));
    for (auto& notifier : notifiers) {
        auto iter = std::find(notifier_ids.begin(), notifier_ids.end(), notifier.id());
        ASSERT_THAT(iter, Ne(notifier_ids.end()));
    }
}

TYPED_TEST(ServiceEventTest, listing_all_notifiers_stops_on_request) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_NOTIFIERS = 13;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_notifiers(NUMBER_OF_NOTIFIERS).create().value();

    std::vector<iox2::Notifier<SERVICE_TYPE>> notifiers;
    notifiers.reserve(NUMBER_OF_NOTIFIERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_NOTIFIERS; ++idx) {
        notifiers.push_back(sut.notifier_builder().create().value());
    }

    auto counter = 0;
    sut.dynamic_config().list_notifiers([&](auto) -> auto {
        counter++;
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServiceEventTest, notifier_details_are_correct) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().create().value();

    iox2::Notifier<SERVICE_TYPE> notifier = sut.notifier_builder().create().value();

    auto counter = 0;
    sut.dynamic_config().list_notifiers([&](auto notifier_details_view) -> auto {
        counter++;
        EXPECT_TRUE(notifier_details_view.notifier_id() == notifier.id());
        EXPECT_TRUE(notifier_details_view.node_id() == node.id());
        return CallbackProgression::Continue;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServiceEventTest, notifier_details_contain_the_port_name) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto port_name = PortName::create("notifier_with_a_name").value();

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().create().value();
    auto notifier = sut.notifier_builder().name(port_name).create().value();

    auto counter = 0;
    sut.dynamic_config().list_notifiers([&](auto details_view) -> auto {
        counter++;
        EXPECT_THAT(details_view.notifier_name().to_string().unchecked_access().c_str(),
                    StrEq(port_name.to_string().unchecked_access().c_str()));
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServiceEventTest, listing_all_listeners_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_LISTENERS = 17;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_listeners(NUMBER_OF_LISTENERS).create().value();

    std::vector<iox2::Listener<SERVICE_TYPE>> listeners;
    listeners.reserve(NUMBER_OF_LISTENERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_LISTENERS; ++idx) {
        listeners.push_back(sut.listener_builder().create().value());
    }

    std::vector<UniqueListenerId> listener_ids;
    listener_ids.reserve(NUMBER_OF_LISTENERS);
    sut.dynamic_config().list_listeners([&](auto listener_details_view) -> auto {
        listener_ids.push_back(listener_details_view.listener_id());
        return CallbackProgression::Continue;
    });

    ASSERT_THAT(listener_ids.size(), Eq(NUMBER_OF_LISTENERS));
    for (auto& listener : listeners) {
        auto iter = std::find(listener_ids.begin(), listener_ids.end(), listener.id());
        ASSERT_THAT(iter, Ne(listener_ids.end()));
    }
}

TYPED_TEST(ServiceEventTest, listing_all_listeners_stops_on_request) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_LISTENERS = 13;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_listeners(NUMBER_OF_LISTENERS).create().value();

    std::vector<iox2::Listener<SERVICE_TYPE>> listeners;
    listeners.reserve(NUMBER_OF_LISTENERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_LISTENERS; ++idx) {
        listeners.push_back(sut.listener_builder().create().value());
    }

    auto counter = 0;
    sut.dynamic_config().list_listeners([&](auto) -> auto {
        counter++;
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServiceEventTest, listener_details_are_correct) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().create().value();

    iox2::Listener<SERVICE_TYPE> listener = sut.listener_builder().create().value();

    auto counter = 0;
    sut.dynamic_config().list_listeners([&](auto listener_details_view) -> auto {
        counter++;
        EXPECT_TRUE(listener_details_view.listener_id() == listener.id());
        EXPECT_TRUE(listener_details_view.node_id() == node.id());
        return CallbackProgression::Continue;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServiceEventTest, listener_details_contain_the_port_name) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto port_name = PortName::create("listener_with_a_name").value();

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().create().value();
    auto listener = sut.listener_builder().name(port_name).create().value();

    auto counter = 0;
    sut.dynamic_config().list_listeners([&](auto details_view) -> auto {
        counter++;
        EXPECT_THAT(details_view.listener_name().to_string().unchecked_access().c_str(),
                    StrEq(port_name.to_string().unchecked_access().c_str()));
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServiceEventTest, monofier_notifies_selected_listener_and_stops_iteration) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().max_listeners(2).create().value();
    auto notifier = service.notifier_builder().create().value();
    auto first = service.listener_builder().name(PortName::create("first").value()).create().value();
    auto second = service.listener_builder().name(PortName::create("second").value()).create().value();
    size_t visits = 0;
    notifier.for_each_listener([&](auto, auto) -> auto {
        ++visits;
        return CallbackProgression::Stop;
    });
    ASSERT_THAT(visits, Eq(1));

    notifier.for_each_listener([&](auto mono, auto details) -> auto {
        if (details.listener_name().to_string() == first.name().to_string()) {
            EXPECT_TRUE(mono.notify_with_custom_event_id(EventId(3)).has_value());
            return CallbackProgression::Stop;
        }
        return CallbackProgression::Continue;
    });
    ASSERT_THAT(first.try_wait([](auto event) -> void { EXPECT_THAT(event.id(), Eq(EventId(3))); }).value(), Eq(1));
    ASSERT_THAT(second.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, monofier_notifies_with_default_event_id) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    auto second = fixture.service.listener_builder().create().value();
    fixture.notifier.for_each_listener([&](auto mono, auto details) -> auto {
        if (details.listener_id() == fixture.listener.id()) {
            EXPECT_TRUE(mono.notify().has_value());
            return CallbackProgression::Stop;
        }
        return CallbackProgression::Continue;
    });
    ASSERT_THAT(fixture.listener.try_wait([](auto event) -> void { EXPECT_THAT(event.id(), Eq(EventId(0))); }).value(),
                Eq(1));
    ASSERT_THAT(second.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, copied_listener_key_notifies_with_default_event_id) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    auto second = fixture.service.listener_builder().create().value();
    bb::Optional<ListenerKey> saved;
    fixture.notifier.for_each_listener([&](auto mono, auto details) -> auto {
        if (details.listener_id() == fixture.listener.id()) {
            auto key = mono.listener_key();
            saved = key; // copy is independently owned
            return CallbackProgression::Stop;
        }
        return CallbackProgression::Continue;
    });
    ASSERT_TRUE(saved.has_value());
    auto copy = *saved;
    EXPECT_TRUE(fixture.notifier.notify_single_listener(copy).has_value());
    ASSERT_THAT(fixture.listener.try_wait([](auto event) -> void { EXPECT_THAT(event.id(), Eq(EventId(0))); }).value(),
                Eq(1));
    ASSERT_THAT(second.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, copied_listener_key_notifies_with_custom_event_id) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    auto second = fixture.service.listener_builder().create().value();
    bb::Optional<ListenerKey> saved;
    fixture.notifier.for_each_listener([&](auto mono, auto details) -> auto {
        if (details.listener_id() == fixture.listener.id()) {
            auto key = mono.listener_key();
            saved = key; // copy is independently owned
            return CallbackProgression::Stop;
        }
        return CallbackProgression::Continue;
    });
    ASSERT_TRUE(saved.has_value());
    auto copy = *saved;
    EXPECT_TRUE(fixture.notifier.notify_single_listener_with_custom_event_id(copy, EventId(4)).has_value());
    ASSERT_THAT(fixture.listener.try_wait([](auto event) -> void { EXPECT_THAT(event.id(), Eq(EventId(4))); }).value(),
                Eq(1));
    ASSERT_THAT(second.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, copied_listener_key_can_be_reused_for_multiple_notifications) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    bb::Optional<ListenerKey> saved;
    fixture.notifier.for_each_listener([&](auto mono, auto) -> auto {
        saved = mono.listener_key();
        return CallbackProgression::Stop;
    });
    ASSERT_TRUE(saved.has_value());
    auto copy = *saved;
    std::vector<EventId> received;
    auto collect_event = [&](auto event) -> void { received.push_back(event.id()); };
    EXPECT_TRUE(fixture.notifier.notify_single_listener(copy).has_value());
    ASSERT_THAT(fixture.listener.try_wait(collect_event).value(), Eq(1));
    EXPECT_TRUE(fixture.notifier.notify_single_listener_with_custom_event_id(copy, EventId(4)).has_value());
    ASSERT_THAT(fixture.listener.try_wait(collect_event).value(), Eq(1));
    EXPECT_THAT(received, ElementsAre(EventId(0), EventId(4)));
}

TYPED_TEST(ServiceEventTest, moving_a_listener_key_invalidates_only_the_source) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    bb::Optional<ListenerKey> saved;
    fixture.notifier.for_each_listener([&](auto mono, auto) -> auto {
        saved = mono.listener_key();
        return CallbackProgression::Stop;
    });
    ASSERT_TRUE(saved.has_value());

    auto check_moved_from = [&](const ListenerKey& key) -> void {
        auto result = fixture.notifier.notify_single_listener(key);
        ASSERT_FALSE(result.has_value());
        EXPECT_THAT(result.error(), Eq(NotifierNotifyError::InvalidListenerKey));
        auto custom = fixture.notifier.notify_single_listener_with_custom_event_id(key, EventId(4));
        ASSERT_FALSE(custom.has_value());
        EXPECT_THAT(custom.error(), Eq(NotifierNotifyError::InvalidListenerKey));
        EXPECT_THAT(fixture.listener.try_wait([](auto) -> void { }).value(), Eq(0));
    };

    auto moved = std::move(*saved);
    // NOLINTJUSTIFICATION Verify that move construction leaves the source key unusable for notification.
    // NOLINTNEXTLINE(bugprone-use-after-move,hicpp-invalid-access-moved,clang-analyzer-cplusplus.Move)
    check_moved_from(*saved);
    ASSERT_TRUE(fixture.notifier.notify_single_listener(moved).has_value());
    EXPECT_THAT(fixture.listener.try_wait([](auto) -> void { }).value(), Eq(1));

    *saved = std::move(moved);
    // NOLINTJUSTIFICATION Verify that move assignment leaves the source key unusable for notification.
    // NOLINTNEXTLINE(bugprone-use-after-move,hicpp-invalid-access-moved,clang-analyzer-cplusplus.Move)
    check_moved_from(moved);
    ASSERT_TRUE(fixture.notifier.notify_single_listener_with_custom_event_id(*saved, EventId(4)).has_value());
    EXPECT_THAT(fixture.listener.try_wait([](auto) -> void { }).value(), Eq(1));
}

TYPED_TEST(ServiceEventTest, assigning_listener_keys_replaces_the_target_and_preserves_ownership) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    auto second = fixture.service.listener_builder().create().value();
    bb::Optional<ListenerKey> first_key;
    bb::Optional<ListenerKey> second_key;
    fixture.notifier.for_each_listener([&](auto mono, auto details) -> auto {
        if (details.listener_id() == fixture.listener.id()) {
            first_key = mono.listener_key();
        } else if (details.listener_id() == second.id()) {
            second_key = mono.listener_key();
        }
        return CallbackProgression::Continue;
    });
    ASSERT_TRUE(first_key.has_value());
    ASSERT_TRUE(second_key.has_value());

    auto target = *first_key;
    target = *second_key;
    second_key.reset();
    ASSERT_TRUE(fixture.notifier.notify_single_listener(target).has_value());
    EXPECT_THAT(second.try_wait([](auto) -> void { }).value(), Eq(1));
    EXPECT_THAT(fixture.listener.try_wait([](auto) -> void { }).value(), Eq(0));

    target = std::move(*first_key);
    first_key.reset();
    ASSERT_TRUE(fixture.notifier.notify_single_listener(target).has_value());
    EXPECT_THAT(fixture.listener.try_wait([](auto) -> void { }).value(), Eq(1));
    EXPECT_THAT(second.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, single_listener_custom_event_id_accepts_maximum) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t MAX_EVENT_ID_VALUE = 8;
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(iox2::testing::generate_service_name())
                       .event()
                       .event_id_max_value(MAX_EVENT_ID_VALUE)
                       .create()
                       .value();
    auto notifier = service.notifier_builder().create().value();
    auto listener = service.listener_builder().create().value();
    bb::Optional<ListenerKey> saved;
    notifier.for_each_listener([&](auto mono, auto) -> auto {
        saved = mono.listener_key();
        return CallbackProgression::Stop;
    });
    ASSERT_TRUE(saved.has_value());
    EXPECT_TRUE(notifier.notify_single_listener_with_custom_event_id(*saved, EventId(MAX_EVENT_ID_VALUE)).has_value());
    ASSERT_THAT(listener.try_wait([&](auto event) -> void { EXPECT_THAT(event.id(), Eq(EventId(MAX_EVENT_ID_VALUE))); })
                    .value(),
                Eq(1));
}

TYPED_TEST(ServiceEventTest, single_listener_rejects_default_and_custom_event_ids_above_maximum) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t MAX_EVENT_ID_VALUE = 8;
    constexpr uint64_t OUT_OF_BOUNDS_EVENT_ID = MAX_EVENT_ID_VALUE + 1;
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(iox2::testing::generate_service_name())
                       .event()
                       .event_id_max_value(MAX_EVENT_ID_VALUE)
                       .create()
                       .value();
    const auto invalid_id = EventId(OUT_OF_BOUNDS_EVENT_ID);
    auto notifier = service.notifier_builder().default_event_id(invalid_id).create().value();
    auto listener = service.listener_builder().create().value();
    auto expect_out_of_bounds = [](const auto& result) -> void {
        ASSERT_FALSE(result.has_value());
        EXPECT_THAT(result.error(), Eq(NotifierNotifyError::EventIdOutOfBounds));
    };
    bb::Optional<ListenerKey> saved;
    notifier.for_each_listener([&](auto mono, auto) -> auto {
        expect_out_of_bounds(mono.notify());
        expect_out_of_bounds(mono.notify_with_custom_event_id(invalid_id));
        saved = mono.listener_key();
        return CallbackProgression::Stop;
    });
    ASSERT_TRUE(saved.has_value());
    expect_out_of_bounds(notifier.notify_single_listener(*saved));
    expect_out_of_bounds(notifier.notify_single_listener_with_custom_event_id(*saved, invalid_id));
    ASSERT_THAT(listener.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, foreign_service_rejects_listener_key) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto fixture = ServiceEventTestFixture<TestFixture::TYPE>();
    bb::Optional<ListenerKey> saved;
    fixture.notifier.for_each_listener([&](auto mono, auto) -> auto {
        saved = mono.listener_key();
        return CallbackProgression::Stop;
    });
    ASSERT_TRUE(saved.has_value());
    auto foreign_service =
        fixture.node.service_builder(iox2::testing::generate_service_name()).event().create().value();
    auto foreign_notifier = foreign_service.notifier_builder().create().value();
    auto foreign = foreign_notifier.notify_single_listener(*saved);
    ASSERT_FALSE(foreign.has_value());
    EXPECT_THAT(foreign.error(), Eq(NotifierNotifyError::InvalidListenerKey));
    ASSERT_THAT(fixture.listener.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, stale_listener_key_is_rejected_after_slot_reuse) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(iox2::testing::generate_service_name()).event().max_listeners(1).create().value();
    auto notifier = service.notifier_builder().create().value();
    bb::Optional<ListenerKey> saved;
    {
        auto first = service.listener_builder().create().value();
        notifier.for_each_listener([&](auto mono, auto) -> auto {
            saved = mono.listener_key();
            return CallbackProgression::Stop;
        });
    }
    ASSERT_TRUE(saved.has_value());
    auto replacement = service.listener_builder().create().value();
    auto stale = notifier.notify_single_listener(*saved);
    ASSERT_FALSE(stale.has_value());
    EXPECT_THAT(stale.error(), Eq(NotifierNotifyError::InvalidListenerKey));
    ASSERT_THAT(replacement.try_wait([](auto) -> void { }).value(), Eq(0));
}

TYPED_TEST(ServiceEventTest, notifier_iteration_sees_listeners_created_after_empty_iteration) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(iox2::testing::generate_service_name()).event().create().value();
    auto notifier = service.notifier_builder().create().value();
    size_t visits = 0;
    notifier.for_each_listener([&](auto, auto) -> auto {
        ++visits;
        return CallbackProgression::Continue;
    });
    EXPECT_THAT(visits, Eq(0));
    auto first = service.listener_builder().create().value();
    auto second = service.listener_builder().create().value();
    notifier.for_each_listener([&](auto, auto) -> auto {
        ++visits;
        return CallbackProgression::Continue;
    });
    EXPECT_THAT(visits, Eq(2));
}

TYPED_TEST(ServiceEventTest, only_max_notifiers_can_be_created) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().max_notifiers(1).create().value();
    auto notifier = bb::Optional<Notifier<SERVICE_TYPE>>(service.notifier_builder().create().value());

    auto failing_sut = service.notifier_builder().create();
    ASSERT_FALSE(failing_sut.has_value());

    notifier.reset();

    auto sut = service.notifier_builder().create();
    ASSERT_TRUE(sut.has_value());
}

TYPED_TEST(ServiceEventTest, only_max_listeners_can_be_created) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().max_listeners(1).create().value();
    auto listener = bb::Optional<Listener<SERVICE_TYPE>>(service.listener_builder().create().value());

    auto failing_sut = service.listener_builder().create();
    ASSERT_FALSE(failing_sut.has_value());

    listener.reset();

    auto sut = service.listener_builder().create();
    ASSERT_TRUE(sut.has_value());
}

TYPED_TEST(ServiceEventTest, port_names_can_be_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().max_listeners(1).create().value();

    const auto notifier_name = PortName::create("yell").value();
    const auto listener_name = PortName::create("wiretap").value();

    auto notifer = service.notifier_builder().name(notifier_name).create().value();
    auto listener = service.listener_builder().name(listener_name).create().value();

    ASSERT_THAT(notifer.name().to_string(), notifier_name.to_string());
    ASSERT_THAT(listener.name().to_string(), listener_name.to_string());
}

TYPED_TEST(ServiceEventTest, service_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_LISTENERS = 7;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).event().max_listeners(NUMBER_OF_LISTENERS);
}

TYPED_TEST(ServiceEventTest, service_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_LISTENERS = 7;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto builder = node.service_builder(service_name).event().max_listeners(NUMBER_OF_LISTENERS);
    auto sut = node.service_builder(service_name).event();
    sut = std::move(builder);

    auto service = std::move(sut).create().value();
    ASSERT_THAT(service.static_config().max_listeners(), Eq(NUMBER_OF_LISTENERS));
}

TYPED_TEST(ServiceEventTest, notifier_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().create().value();

    auto sut = service.notifier_builder().name(PortName::create("yell").value());
}

TYPED_TEST(ServiceEventTest, notifier_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().create().value();

    const auto notifier_name = PortName::create("yell").value();
    auto builder = service.notifier_builder().name(notifier_name);
    auto sut = service.notifier_builder();
    sut = std::move(builder);
    auto notifier = std::move(sut).create().value();

    ASSERT_THAT(notifier.name().to_string(), notifier_name.to_string());
}

TYPED_TEST(ServiceEventTest, listener_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().create().value();

    auto sut = service.listener_builder().name(PortName::create("wiretap").value());
}

TYPED_TEST(ServiceEventTest, listener_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).event().create().value();

    const auto listener_name = PortName::create("wiretap").value();
    auto builder = service.listener_builder().name(listener_name);
    auto sut = service.listener_builder();
    sut = std::move(builder);
    auto listener = std::move(sut).create().value();

    ASSERT_THAT(listener.name().to_string(), listener_name.to_string());
}
} // namespace
