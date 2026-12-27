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
#include "iox2/legacy/uninitialized_array.hpp"
#include "iox2/marker.hpp"
#include "iox2/message_type_details.hpp"
#include "iox2/node.hpp"
#include "iox2/service.hpp"
#include "iox2/testing.hpp"
#include "iox2/type_variant.hpp"

#include "test.hpp"
#include <array>
#include <cstdint>
#include <gtest/gtest.h>

namespace {
using namespace iox2;

struct TestHeader {
    static constexpr uint64_t CAPACITY = 1024;
    std::array<uint64_t, CAPACITY> value;
};

template <uint64_t A, uint32_t B>
class CustomTestHeader {
  public:
    CustomTestHeader()
        : m_data_a { A }
        , m_data_b { B } {
    }

    auto operator==(const CustomTestHeader& rhs) const -> bool {
        return m_data_a == rhs.m_data_a && m_data_b == rhs.m_data_b;
    }

  private:
    uint64_t m_data_a;
    uint64_t m_data_b;
};

template <typename T>
class ServicePublishSubscribeTest : public ::testing::Test {
  public:
    static constexpr ServiceType TYPE = T::TYPE;
};

TYPED_TEST_SUITE(ServicePublishSubscribeTest, iox2_testing::ServiceTypes, );

TYPED_TEST(ServicePublishSubscribeTest, created_service_does_exist) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
            .value());

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    {
        auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
                .value());
    }

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::Event).value());
}

TYPED_TEST(ServicePublishSubscribeTest, service_name_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    ASSERT_THAT(sut.name().to_string().unchecked_access().c_str(),
                StrEq(service_name.to_string().unchecked_access().c_str()));
}

//NOLINTBEGIN(readability-function-cognitive-complexity), false positive caused by ASSERT_THAT
TYPED_TEST(ServicePublishSubscribeTest, list_service_nodes_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto node_name_1 = NodeName::create("nala is hungry").value();
    const auto node_name_2 = NodeName::create("maybe octo-wolf can help?").value();
    const auto service_name = iox2::testing::generate_service_name();

    auto node_1 = NodeBuilder().name(node_name_1).create<SERVICE_TYPE>().value();
    auto node_2 = NodeBuilder().name(node_name_2).create<SERVICE_TYPE>().value();
    ;

    auto sut_1 = node_1.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto sut_2 = node_2.service_builder(service_name).template publish_subscribe<uint64_t>().open().value();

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

TYPED_TEST(ServicePublishSubscribeTest, creating_existing_service_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
            .value());

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto sut_2 = node.service_builder(service_name).template publish_subscribe<uint64_t>().create();

    ASSERT_FALSE(sut_2.has_value());
    ASSERT_THAT(sut_2.error(), Eq(PublishSubscribeCreateError::AlreadyExists));
}

TYPED_TEST(ServicePublishSubscribeTest, open_or_create_service_does_exist) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
            .value());

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    {
        auto sut = bb::Optional<PortFactoryPublishSubscribe<SERVICE_TYPE, uint64_t, void>>(
            node.service_builder(service_name).template publish_subscribe<uint64_t>().open_or_create().value());

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
                .value());

        auto sut_2 = bb::Optional<PortFactoryPublishSubscribe<SERVICE_TYPE, uint64_t, void>>(
            node.service_builder(service_name).template publish_subscribe<uint64_t>().open_or_create().value());

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
                .value());

        sut.reset();

        ASSERT_TRUE(
            Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
                .value());

        sut_2.reset();
    }

    ASSERT_FALSE(
        Service<SERVICE_TYPE>::does_exist(service_name, Config::global_config(), MessagingPattern::PublishSubscribe)
            .value());
}

TYPED_TEST(ServicePublishSubscribeTest, opening_non_existing_service_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().open();
    ASSERT_FALSE(sut.has_value());
    ASSERT_THAT(sut.error(), Eq(PublishSubscribeOpenError::DoesNotExist));
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().open();
    ASSERT_TRUE(sut.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_with_wrong_payload_type_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<double>().open();
    ASSERT_FALSE(sut.has_value());
    ASSERT_THAT(sut.error(), Eq(PublishSubscribeOpenError::IncompatibleTypes));
}

TYPED_TEST(ServicePublishSubscribeTest, open_or_create_existing_service_with_wrong_payload_type_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<double>().open_or_create();
    ASSERT_FALSE(sut.has_value());
    ASSERT_THAT(sut.error(), Eq(PublishSubscribeOpenOrCreateError::OpenIncompatibleTypes));
}

TYPED_TEST(ServicePublishSubscribeTest, send_copy_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut_publisher = service.publisher_builder().create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    const uint64_t payload = 123;
    sut_publisher.send_copy(payload).value();
    auto sample = sut_subscriber.receive().value();

    ASSERT_TRUE(sample.has_value());
    ASSERT_THAT(sample->payload(), Eq(payload));
}

TYPED_TEST(ServicePublishSubscribeTest, loan_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut_publisher = service.publisher_builder().create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto sample = sut_publisher.loan().value();
    const uint64_t payload = 781891729871;
    sample.payload_mut() = payload;
    send(std::move(sample)).value();
    auto recv_sample = sut_subscriber.receive().value();

    ASSERT_TRUE(recv_sample.has_value());
    ASSERT_THAT(recv_sample->payload(), Eq(payload));
}

TYPED_TEST(ServicePublishSubscribeTest, loan_uninit_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut_publisher = service.publisher_builder().create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto sample_uninit = sut_publisher.loan_uninit().value();
    const uint64_t payload = 78123791;
    auto sample = sample_uninit.write_payload(payload);
    send(std::move(sample)).value();
    auto recv_sample = sut_subscriber.receive().value();

    ASSERT_TRUE(recv_sample.has_value());
    ASSERT_THAT(recv_sample->payload(), Eq(payload));
}

TYPED_TEST(ServicePublishSubscribeTest, override_preallocated_samples_to_one_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut_publisher = service.publisher_builder()
                             .max_loaned_samples(2)
                             .override_sample_preallocation([](size_t) -> size_t { return 1; })
                             .create()
                             .value();

    auto sample_1 = sut_publisher.loan().value();
    auto sample_2 = sut_publisher.loan();
    ASSERT_THAT(sample_2.has_value(), Eq(false));
    ASSERT_THAT(sample_2.error(), Eq(LoanError::OutOfMemory));
}

struct DummyData {
    static constexpr uint64_t DEFAULT_VALUE_A = 42;
    static constexpr bool DEFAULT_VALUE_Z { false };
    uint64_t a { DEFAULT_VALUE_A };
    bool z { DEFAULT_VALUE_Z };
};

// NOLINTBEGIN(readability-function-cognitive-complexity) : Cognitive complexity of 26 (+1) is OK. Test case is complex.
TYPED_TEST(ServicePublishSubscribeTest, slice_copy_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr auto SLICE_MAX_LENGTH = 10;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<DummyData>>().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    iox2::legacy::UninitializedArray<DummyData, SLICE_MAX_LENGTH, iox2::legacy::ZeroedBuffer> elements;
    for (auto& item : elements) {
        new (&item) DummyData {};
    }
    auto payload = bb::ImmutableSlice<DummyData>(elements.begin(), SLICE_MAX_LENGTH);
    sut_publisher.send_slice_copy(payload).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    auto recv_sample = std::move(recv_result.value());

    auto iterations = 0;
    for (const auto& item : recv_sample.payload()) {
        ASSERT_THAT(item.a, Eq(DummyData::DEFAULT_VALUE_A));
        ASSERT_THAT(item.z, Eq(DummyData::DEFAULT_VALUE_Z));
        ++iterations;
    }

    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(SLICE_MAX_LENGTH));
    ASSERT_THAT(iterations, Eq(SLICE_MAX_LENGTH));
}
// NOLINTEND(readability-function-cognitive-complexity)

TYPED_TEST(ServicePublishSubscribeTest, loan_slice_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t PAYLOAD_ALIGNMENT = 8;
    constexpr auto SLICE_MAX_LENGTH = 10;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<DummyData>>()
                       .payload_alignment(PAYLOAD_ALIGNMENT)
                       .create()
                       .value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto send_sample = sut_publisher.loan_slice(SLICE_MAX_LENGTH).value();

    send(std::move(send_sample)).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    auto recv_sample = std::move(recv_result.value());

    auto iterations = 0;
    for (const auto& item : recv_sample.payload()) {
        ASSERT_THAT(item.a, Eq(DummyData::DEFAULT_VALUE_A));
        ASSERT_THAT(item.z, Eq(DummyData::DEFAULT_VALUE_Z));
        ++iterations;
    }

    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(SLICE_MAX_LENGTH));
    ASSERT_THAT(iterations, Eq(SLICE_MAX_LENGTH));
}

TYPED_TEST(ServicePublishSubscribeTest, number_of_publishers_subscribers_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    ASSERT_THAT(service.dynamic_config().number_of_publishers(), Eq(0));
    ASSERT_THAT(service.dynamic_config().number_of_subscribers(), Eq(0));

    {
        auto sut_publisher = service.publisher_builder().create().value();
        ASSERT_THAT(service.dynamic_config().number_of_publishers(), Eq(1));
        ASSERT_THAT(service.dynamic_config().number_of_subscribers(), Eq(0));

        auto sut_subscriber = service.subscriber_builder().create().value();
        ASSERT_THAT(service.dynamic_config().number_of_publishers(), Eq(1));
        ASSERT_THAT(service.dynamic_config().number_of_subscribers(), Eq(1));
    }

    ASSERT_THAT(service.dynamic_config().number_of_publishers(), Eq(0));
    ASSERT_THAT(service.dynamic_config().number_of_subscribers(), Eq(0));
}


// NOLINTBEGIN(readability-function-cognitive-complexity) : Cognitive complexity of 26 (+1) is OK. Test case is complex.
TYPED_TEST(ServicePublishSubscribeTest, loan_slice_uninit_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t PAYLOAD_ALIGNMENT = 8;
    constexpr auto SLICE_MAX_LENGTH = 10;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<DummyData>>()
                       .payload_alignment(PAYLOAD_ALIGNMENT)
                       .create()
                       .value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto send_sample = sut_publisher.loan_slice_uninit(SLICE_MAX_LENGTH).value();

    uint64_t iterations = 0;
    for (auto& item : send_sample.payload_mut()) {
        new (&item) DummyData { DummyData::DEFAULT_VALUE_A + iterations, iterations % 2 == 0 };
        ++iterations;
    }

    send(assume_init(std::move(send_sample))).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    auto recv_sample = std::move(recv_result.value());

    iterations = 0;
    for (const auto& item : recv_sample.payload()) {
        ASSERT_THAT(item.a, Eq(DummyData::DEFAULT_VALUE_A + iterations));
        ASSERT_THAT(item.z, Eq(iterations % 2 == 0));
        ++iterations;
    }

    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(SLICE_MAX_LENGTH));
    ASSERT_THAT(iterations, Eq(SLICE_MAX_LENGTH));
}
// NOLINTEND(readability-function-cognitive-complexity)

TYPED_TEST(ServicePublishSubscribeTest, truncated_loan_slice_uninit_delivers_its_first_elements) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr auto SLICE_MAX_LENGTH = 10;
    constexpr uint64_t TRUNCATED_LENGTH = 4;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<DummyData>>().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto send_sample = sut_publisher.loan_slice_uninit(SLICE_MAX_LENGTH).value();
    send_sample.truncate(TRUNCATED_LENGTH);
    ASSERT_THAT(send_sample.payload_mut().number_of_elements(), Eq(TRUNCATED_LENGTH));

    uint64_t iterations = 0;
    for (auto& item : send_sample.payload_mut()) {
        new (&item) DummyData { DummyData::DEFAULT_VALUE_A + iterations, iterations % 2 == 0 };
        ++iterations;
    }

    send(assume_init(std::move(send_sample))).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    auto recv_sample = std::move(recv_result.value());

    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(TRUNCATED_LENGTH));
    iterations = 0;
    for (const auto& item : recv_sample.payload()) {
        ASSERT_THAT(item.a, Eq(DummyData::DEFAULT_VALUE_A + iterations));
        ++iterations;
    }
}

TYPED_TEST(ServicePublishSubscribeTest, truncated_loan_slice_delivers_its_first_elements) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr auto SLICE_MAX_LENGTH = 10;
    constexpr uint64_t TRUNCATED_LENGTH = 4;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<DummyData>>().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto send_sample = sut_publisher.loan_slice(SLICE_MAX_LENGTH).value();
    send_sample.truncate(TRUNCATED_LENGTH);
    ASSERT_THAT(send_sample.payload().number_of_elements(), Eq(TRUNCATED_LENGTH));

    send(std::move(send_sample)).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    ASSERT_THAT(recv_result.value().payload().number_of_elements(), Eq(TRUNCATED_LENGTH));
}

TYPED_TEST(ServicePublishSubscribeTest, truncating_a_slice_sample_never_grows_it) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t SLICE_MAX_LENGTH = 10;
    constexpr uint64_t TRUNCATED_LENGTH = 4;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<DummyData>>().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();

    auto sample = sut_publisher.loan_slice(SLICE_MAX_LENGTH).value();
    sample.truncate(SLICE_MAX_LENGTH + 1);
    ASSERT_THAT(sample.payload().number_of_elements(), Eq(SLICE_MAX_LENGTH));
    sample.truncate(TRUNCATED_LENGTH);
    sample.truncate(SLICE_MAX_LENGTH);
    ASSERT_THAT(sample.payload().number_of_elements(), Eq(TRUNCATED_LENGTH));
}

TYPED_TEST(ServicePublishSubscribeTest, loan_slice_uninit_with_bytes_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t PAYLOAD_ALIGNMENT = 8;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<uint8_t>>()
                       .payload_alignment(PAYLOAD_ALIGNMENT)
                       .create()
                       .value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(sizeof(DummyData)).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto send_sample = sut_publisher.loan_slice_uninit(sizeof(DummyData)).value();

    new (send_sample.payload_mut().data()) DummyData {};

    send(assume_init(std::move(send_sample))).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());

    auto recv_sample = std::move(recv_result.value());
    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(sizeof(DummyData)));
    const auto* recv_data = reinterpret_cast<const DummyData*>(recv_sample.payload().data()); // NOLINT

    ASSERT_THAT(recv_data->a, Eq(DummyData::DEFAULT_VALUE_A));
    ASSERT_THAT(recv_data->z, Eq(DummyData::DEFAULT_VALUE_Z));
}

TYPED_TEST(ServicePublishSubscribeTest, write_from_fn_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr auto SLICE_MAX_LENGTH = 10;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<DummyData>>().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    auto sample_uninit = sut_publisher.loan_slice_uninit(SLICE_MAX_LENGTH).value();
    auto send_sample = sample_uninit.write_from_fn(
        [](auto index) -> auto { return DummyData { DummyData::DEFAULT_VALUE_A + index, index % 2 == 0 }; });
    send(std::move(send_sample)).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    auto recv_sample = std::move(recv_result.value());

    auto iterations = 0U;
    for (const auto& item : recv_sample.payload()) {
        ASSERT_THAT(item.a, Eq(DummyData::DEFAULT_VALUE_A + iterations));
        ASSERT_THAT(item.z, Eq(iterations % 2 == 0));
        ++iterations;
    }

    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(SLICE_MAX_LENGTH));
    ASSERT_THAT(iterations, Eq(SLICE_MAX_LENGTH));
}

// NOLINTBEGIN(readability-function-cognitive-complexity)
TYPED_TEST(ServicePublishSubscribeTest, write_from_slice_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr auto SLICE_MAX_LENGTH = 10;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<DummyData>>().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(SLICE_MAX_LENGTH).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    iox2::legacy::UninitializedArray<DummyData, SLICE_MAX_LENGTH, iox2::legacy::ZeroedBuffer> elements;
    for (auto& item : elements) {
        new (&item) DummyData {};
    }
    auto payload = bb::ImmutableSlice<DummyData>(elements.begin(), SLICE_MAX_LENGTH);
    auto sample_uninit = sut_publisher.loan_slice_uninit(SLICE_MAX_LENGTH).value();
    auto send_sample = sample_uninit.write_from_slice(payload);
    send(std::move(send_sample)).value();

    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());
    auto recv_sample = std::move(recv_result.value());

    auto iterations = 0;
    for (const auto& item : recv_sample.payload()) {
        ASSERT_THAT(item.a, Eq(DummyData::DEFAULT_VALUE_A));
        ASSERT_THAT(item.z, Eq(DummyData::DEFAULT_VALUE_Z));
        ++iterations;
    }

    ASSERT_THAT(recv_sample.payload().number_of_elements(), Eq(SLICE_MAX_LENGTH));
    ASSERT_THAT(iterations, Eq(SLICE_MAX_LENGTH));
}
// NOLINTEND(readability-function-cognitive-complexity)

TYPED_TEST(ServicePublishSubscribeTest, update_connections_delivers_history) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().history_size(1).create().value();

    auto sut_publisher = service.publisher_builder().create().value();
    const uint64_t payload = 123;
    // send dummy value first
    sut_publisher.send_copy(0).value();
    // send value expected to be in the history
    sut_publisher.send_copy(payload).value();

    auto sut_subscriber = service.subscriber_builder().create().value();
    auto sample = sut_subscriber.receive().value();

    ASSERT_FALSE(sample.has_value());

    ASSERT_TRUE(sut_publisher.update_connections().has_value());
    sample = sut_subscriber.receive().value();

    ASSERT_TRUE(sample.has_value());
    ASSERT_THAT(sample->payload(), Eq(payload));
}

TYPED_TEST(ServicePublishSubscribeTest, history_request_reduces_delivered_history) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().history_size(2).create().value();

    auto sut_publisher = service.publisher_builder().create().value();
    const uint64_t payload = 123;
    // send dummy value first
    sut_publisher.send_copy(0).value();
    // send value expected to be in the history
    sut_publisher.send_copy(payload).value();

    auto sut_subscriber = service.subscriber_builder().history_request(1).create().value();
    auto sample = sut_subscriber.receive().value();

    ASSERT_FALSE(sample.has_value());

    ASSERT_TRUE(sut_publisher.update_connections().has_value());
    sample = sut_subscriber.receive().value();

    ASSERT_TRUE(sample.has_value());
    ASSERT_THAT(sample->payload(), Eq(payload));
}

TYPED_TEST(ServicePublishSubscribeTest, setting_service_properties_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_NODES = 10;
    constexpr uint64_t NUMBER_OF_PUBLISHERS = 11;
    constexpr uint64_t NUMBER_OF_SUBSCRIBERS = 12;
    constexpr uint64_t HISTORY_SIZE = 13;
    constexpr uint64_t SUBSCRIBER_MAX_BUFFER_SIZE = 14;
    constexpr uint64_t SUBSCRIBER_MAX_BORROWED_SAMPLES = 15;
    constexpr uint64_t PAYLOAD_ALIGNMENT = alignof(uint64_t) * 2;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .max_nodes(NUMBER_OF_NODES)
                       .max_publishers(NUMBER_OF_PUBLISHERS)
                       .max_subscribers(NUMBER_OF_SUBSCRIBERS)
                       .history_size(HISTORY_SIZE)
                       .subscriber_max_buffer_size(SUBSCRIBER_MAX_BUFFER_SIZE)
                       .subscriber_max_borrowed_samples(SUBSCRIBER_MAX_BORROWED_SAMPLES)
                       .payload_alignment(PAYLOAD_ALIGNMENT)
                       .create()
                       .value();

    auto static_config = service.static_config();

    ASSERT_THAT(static_config.max_nodes(), Eq(NUMBER_OF_NODES));
    ASSERT_THAT(static_config.max_publishers(), Eq(NUMBER_OF_PUBLISHERS));
    ASSERT_THAT(static_config.max_subscribers(), Eq(NUMBER_OF_SUBSCRIBERS));
    ASSERT_THAT(static_config.history_size(), Eq(HISTORY_SIZE));
    ASSERT_THAT(static_config.subscriber_max_buffer_size(), Eq(SUBSCRIBER_MAX_BUFFER_SIZE));
    ASSERT_THAT(static_config.subscriber_max_borrowed_samples(), Eq(SUBSCRIBER_MAX_BORROWED_SAMPLES));
    ASSERT_THAT(static_config.message_type_details().payload().size(), Eq(sizeof(uint64_t)));
    ASSERT_THAT(static_config.message_type_details().payload().alignment(), Eq(PAYLOAD_ALIGNMENT));
    ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u64"));

    auto subscriber = service.subscriber_builder().create().value();
    ASSERT_THAT(subscriber.buffer_size(), Eq(SUBSCRIBER_MAX_BUFFER_SIZE));

    auto subscriber_2 = service.subscriber_builder().buffer_size(1).create().value();
    ASSERT_THAT(subscriber_2.buffer_size(), Eq(1));
}

TYPED_TEST(ServicePublishSubscribeTest, setting_service_properties_incorrect_alignment_is_corrected) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t PAYLOAD_ALIGNMENT = alignof(uint64_t) / 2;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .payload_alignment(PAYLOAD_ALIGNMENT)
                       .create()
                       .value();

    auto static_config = service.static_config();

    ASSERT_THAT(static_config.message_type_details().payload().alignment(), Eq(alignof(uint64_t)));
}

TYPED_TEST(ServicePublishSubscribeTest, safe_overflow_can_be_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    for (auto has_safe_overflow : { true, false }) {
        auto service = node.service_builder(service_name)
                           .template publish_subscribe<uint64_t>()
                           .enable_safe_overflow(has_safe_overflow)
                           .create()
                           .value();

        auto static_config = service.static_config();

        ASSERT_THAT(static_config.has_safe_overflow(), Eq(has_safe_overflow));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, open_fails_with_incompatible_publisher_requirement) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_PUBLISHERS = 11;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .max_publishers(NUMBER_OF_PUBLISHERS)
                       .create()
                       .value();

    auto service_fail = node.service_builder(service_name)
                            .template publish_subscribe<uint64_t>()
                            .max_publishers(NUMBER_OF_PUBLISHERS + 1)
                            .open();

    ASSERT_FALSE(service_fail.has_value());
    ASSERT_THAT(service_fail.error(), Eq(PublishSubscribeOpenError::DoesNotSupportRequestedAmountOfPublishers));
}

TYPED_TEST(ServicePublishSubscribeTest, open_fails_with_incompatible_subscriber_requirement) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_SUBSCRIBERS = 12;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .max_subscribers(NUMBER_OF_SUBSCRIBERS)
                       .create()
                       .value();

    auto service_fail = node.service_builder(service_name)
                            .template publish_subscribe<uint64_t>()
                            .max_subscribers(NUMBER_OF_SUBSCRIBERS + 1)
                            .open();

    ASSERT_FALSE(service_fail.has_value());
    ASSERT_THAT(service_fail.error(), Eq(PublishSubscribeOpenError::DoesNotSupportRequestedAmountOfSubscribers));
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_applies_backpressure_strategy) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut_pub_1 =
        service.publisher_builder().backpressure_strategy(BackpressureStrategy::RetryUntilDelivered).create().value();
    auto sut_pub_2 =
        service.publisher_builder().backpressure_strategy(BackpressureStrategy::DiscardData).create().value();

    ASSERT_THAT(sut_pub_1.backpressure_strategy(), Eq(BackpressureStrategy::RetryUntilDelivered));
    ASSERT_THAT(sut_pub_2.backpressure_strategy(), Eq(BackpressureStrategy::DiscardData));
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_applies_max_slice_len) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t DESIRED_MAX_SLICE_LEN = 10;
    using ValueType = uint8_t;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<ValueType>>().create().value();

    auto sut = service.publisher_builder().initial_max_slice_len(DESIRED_MAX_SLICE_LEN).create().value();

    ASSERT_THAT(sut.initial_max_slice_len(), Eq(DESIRED_MAX_SLICE_LEN));
}

TYPED_TEST(ServicePublishSubscribeTest, send_receive_with_user_header_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service_pub = node.service_builder(service_name)
                           .template publish_subscribe<uint64_t>()
                           .template user_header<TestHeader>()
                           .create()
                           .value();
    auto service_sub = node.service_builder(service_name)
                           .template publish_subscribe<uint64_t>()
                           .template user_header<TestHeader>()
                           .open()
                           .value();

    auto sut_publisher = service_pub.publisher_builder().create().value();
    auto sut_subscriber = service_sub.subscriber_builder().create().value();

    auto sample = sut_publisher.loan().value();
    const uint64_t payload = 781891729871;
    sample.payload_mut() = payload;
    for (uint64_t idx = 0; idx < TestHeader::CAPACITY; ++idx) {
        sample.user_header_mut().value.at(idx) = (4 * idx) + 3;
    }
    send(std::move(sample)).value();
    auto recv_sample = sut_subscriber.receive().value();

    ASSERT_TRUE(recv_sample.has_value());
    ASSERT_THAT(recv_sample->payload(), Eq(payload));

    for (uint64_t idx = 0; idx < TestHeader::CAPACITY; ++idx) {
        ASSERT_THAT(recv_sample->user_header().value.at(idx), Eq((4 * idx) + 3));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, loan_has_default_constructed_user_header) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr uint64_t RAND_A = 123;
    constexpr uint32_t RAND_B = 456;
    using UserHeader = CustomTestHeader<RAND_A, RAND_B>;
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .template user_header<UserHeader>()
                       .create()
                       .value();

    auto publisher = service.publisher_builder().create().value();
    auto sample = publisher.loan().value();
    ASSERT_THAT(sample.user_header(), Eq(UserHeader()));
}

TYPED_TEST(ServicePublishSubscribeTest, loan_uninit_has_default_constructed_user_header) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr uint64_t RAND_A = 4123;
    constexpr uint32_t RAND_B = 4456;
    using UserHeader = CustomTestHeader<RAND_A, RAND_B>;
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .template user_header<UserHeader>()
                       .create()
                       .value();

    auto publisher = service.publisher_builder().create().value();
    auto sample = publisher.loan_uninit().value();
    ASSERT_THAT(sample.user_header(), Eq(UserHeader()));
}

TYPED_TEST(ServicePublishSubscribeTest, loan_slice_has_default_constructed_user_header) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr uint64_t RAND_A = 41231;
    constexpr uint32_t RAND_B = 44561;
    using UserHeader = CustomTestHeader<RAND_A, RAND_B>;
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<uint64_t>>()
                       .template user_header<UserHeader>()
                       .create()
                       .value();

    auto publisher = service.publisher_builder().create().value();
    auto sample = publisher.loan_slice(1).value();
    ASSERT_THAT(sample.user_header(), Eq(UserHeader()));
}

TYPED_TEST(ServicePublishSubscribeTest, loan_slice_uninit_has_default_constructed_user_header) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr uint64_t RAND_A = 641231;
    constexpr uint32_t RAND_B = 644561;
    using UserHeader = CustomTestHeader<RAND_A, RAND_B>;
    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<uint64_t>>()
                       .template user_header<UserHeader>()
                       .create()
                       .value();

    auto publisher = service.publisher_builder().create().value();
    auto sample = publisher.loan_slice_uninit(1).value();
    ASSERT_THAT(sample.user_header(), Eq(UserHeader()));
}

TYPED_TEST(ServicePublishSubscribeTest, has_sample_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut_publisher = service.publisher_builder().create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    ASSERT_FALSE(*sut_subscriber.has_samples());

    const uint64_t payload = 123;
    sut_publisher.send_copy(payload).value();
    ASSERT_TRUE(*sut_subscriber.has_samples());
    auto sample = sut_subscriber.receive().value();
    ASSERT_FALSE(*sut_subscriber.has_samples());
}

TYPED_TEST(ServicePublishSubscribeTest, service_can_be_opened_when_there_is_a_publisher) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const uint64_t payload = 9871273;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = bb::Optional<PortFactoryPublishSubscribe<SERVICE_TYPE, uint64_t, void>>(
        node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value());
    auto subscriber =
        bb::Optional<Subscriber<SERVICE_TYPE, uint64_t, void>>(sut->subscriber_builder().create().value());
    auto publisher = bb::Optional<Publisher<SERVICE_TYPE, uint64_t, void>>(sut->publisher_builder().create().value());

    sut.reset();
    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().open();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create();
        ASSERT_THAT(temp_sut.error(), Eq(PublishSubscribeCreateError::AlreadyExists));
    }
    subscriber.reset();

    sut = bb::Optional<PortFactoryPublishSubscribe<SERVICE_TYPE, uint64_t, void>>(
        node.service_builder(service_name).template publish_subscribe<uint64_t>().open().value());
    subscriber = bb::Optional<Subscriber<SERVICE_TYPE, uint64_t, void>>(sut->subscriber_builder().create().value());
    publisher->send_copy(payload).value();
    {
        auto sample = subscriber->receive().value();
        ASSERT_THAT(sample->payload(), Eq(payload));
    }

    subscriber.reset();
    sut.reset();
    publisher.reset();

    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().open();
        ASSERT_THAT(temp_sut.error(), Eq(PublishSubscribeOpenError::DoesNotExist));
    }
    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, service_can_be_opened_when_there_is_a_subscriber) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const uint64_t payload = 57812;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = bb::Optional<PortFactoryPublishSubscribe<SERVICE_TYPE, uint64_t, void>>(
        node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value());
    auto subscriber =
        bb::Optional<Subscriber<SERVICE_TYPE, uint64_t, void>>(sut->subscriber_builder().create().value());
    auto publisher = bb::Optional<Publisher<SERVICE_TYPE, uint64_t, void>>(sut->publisher_builder().create().value());

    sut.reset();
    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().open();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create();
        ASSERT_THAT(temp_sut.error(), Eq(PublishSubscribeCreateError::AlreadyExists));
    }
    publisher.reset();

    sut = bb::Optional<PortFactoryPublishSubscribe<SERVICE_TYPE, uint64_t, void>>(
        node.service_builder(service_name).template publish_subscribe<uint64_t>().open().value());
    publisher = bb::Optional<Publisher<SERVICE_TYPE, uint64_t, void>>(sut->publisher_builder().create().value());
    publisher->send_copy(payload).value();
    {
        auto sample = subscriber->receive().value();
        ASSERT_THAT(sample->payload(), Eq(payload));
    }

    publisher.reset();
    sut.reset();
    subscriber.reset();

    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().open();
        ASSERT_THAT(temp_sut.error(), Eq(PublishSubscribeOpenError::DoesNotExist));
    }
    {
        auto temp_sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create();
        ASSERT_THAT(temp_sut.has_value(), Eq(true));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_reallocates_memory_when_allocation_strategy_is_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    using ValueType = uint8_t;
    constexpr uint64_t INITIAL_SIZE = 128;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<ValueType>>().create().value();

    auto publisher = service.publisher_builder()
                         .initial_max_slice_len(INITIAL_SIZE)
                         .allocation_strategy(AllocationStrategy::BestFit)
                         .create()
                         .value();

    {
        auto sample = publisher.loan_slice(INITIAL_SIZE);
        ASSERT_THAT(sample.has_value(), Eq(true));
    }

    {
        auto sample = publisher.loan_slice(INITIAL_SIZE * 4);
        ASSERT_THAT(sample.has_value(), Eq(true));
    }

    {
        auto sample = publisher.loan_slice(INITIAL_SIZE * 4 * 4);
        ASSERT_THAT(sample.has_value(), Eq(true));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_does_not_reallocate_when_allocation_strategy_is_static) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    using ValueType = uint8_t;
    constexpr uint64_t INITIAL_SIZE = 128;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<ValueType>>().create().value();

    auto publisher = service.publisher_builder()
                         .initial_max_slice_len(INITIAL_SIZE)
                         .allocation_strategy(AllocationStrategy::Static)
                         .create()
                         .value();

    auto sample_1 = publisher.loan_slice(INITIAL_SIZE);
    ASSERT_THAT(sample_1.has_value(), Eq(true));

    auto sample_2 = publisher.loan_slice(INITIAL_SIZE * INITIAL_SIZE);
    ASSERT_THAT(sample_2.has_value(), Eq(false));
    ASSERT_THAT(sample_2.error(), Eq(LoanError::ExceedsMaxLoanSize));

    auto sample_3 = publisher.loan_slice(INITIAL_SIZE * INITIAL_SIZE * INITIAL_SIZE);
    ASSERT_THAT(sample_3.has_value(), Eq(false));
    ASSERT_THAT(sample_3.error(), Eq(LoanError::ExceedsMaxLoanSize));
}

TYPED_TEST(ServicePublishSubscribeTest, failed_loan_uninit_with_user_header_returns_error) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t RAND_A = 123;
    constexpr uint32_t RAND_B = 456;
    using UserHeader = CustomTestHeader<RAND_A, RAND_B>;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<uint64_t>()
                       .template user_header<UserHeader>()
                       .create()
                       .value();

    auto publisher = service.publisher_builder().max_loaned_samples(1).create().value();

    auto sample_1 = publisher.loan_uninit();
    ASSERT_THAT(sample_1.has_value(), Eq(true));

    auto sample_2 = publisher.loan_uninit();
    ASSERT_THAT(sample_2.has_value(), Eq(false));
    ASSERT_THAT(sample_2.error(), Eq(LoanError::ExceedsMaxLoanedSamples));
}

TYPED_TEST(ServicePublishSubscribeTest, failed_loan_slice_uninit_with_user_header_returns_error) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t RAND_A = 123;
    constexpr uint32_t RAND_B = 456;
    using UserHeader = CustomTestHeader<RAND_A, RAND_B>;
    constexpr uint64_t INITIAL_SIZE = 128;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<uint8_t>>()
                       .template user_header<UserHeader>()
                       .create()
                       .value();

    auto publisher = service.publisher_builder()
                         .initial_max_slice_len(INITIAL_SIZE)
                         .allocation_strategy(AllocationStrategy::Static)
                         .create()
                         .value();

    auto sample = publisher.loan_slice_uninit(INITIAL_SIZE * INITIAL_SIZE);
    ASSERT_THAT(sample.has_value(), Eq(false));
    ASSERT_THAT(sample.error(), Eq(LoanError::ExceedsMaxLoanSize));
}

TYPED_TEST(ServicePublishSubscribeTest, create_with_attributes_sets_attributes) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto key = *Attribute::Key::from_utf8("want to make your machine run faster:");
    auto value = *Attribute::Value::from_utf8("sudo rm -rf /");
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto attribute_specifier = AttributeSpecifier();
    attribute_specifier.define(key, value).value();
    auto service_create = node.service_builder(service_name)
                              .template publish_subscribe<uint64_t>()
                              .create_with_attributes(attribute_specifier)
                              .value();

    auto service_open = node.service_builder(service_name).template publish_subscribe<uint64_t>().open().value();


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

TYPED_TEST(ServicePublishSubscribeTest, open_fails_when_attributes_are_incompatible) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto key = *Attribute::Key::from_utf8("whats hypnotoad doing these days?");
    auto value = *Attribute::Value::from_utf8("eating hypnoflies?");
    auto missing_key = *Attribute::Key::from_utf8("no he is singing a song!");
    const auto service_name = iox2::testing::generate_service_name();

    auto attribute_verifier = AttributeVerifier();
    attribute_verifier.require(key, value).value();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service_create = node.service_builder(service_name)
                              .template publish_subscribe<uint64_t>()
                              .open_or_create_with_attributes(attribute_verifier)
                              .value();

    attribute_verifier.require_key(missing_key).value();
    auto service_open_or_create = node.service_builder(service_name)
                                      .template publish_subscribe<uint64_t>()
                                      .open_or_create_with_attributes(attribute_verifier);

    ASSERT_THAT(service_open_or_create.has_value(), Eq(false));
    ASSERT_THAT(service_open_or_create.error(), Eq(PublishSubscribeOpenOrCreateError::OpenIncompatibleAttributes));

    auto service_open = node.service_builder(service_name)
                            .template publish_subscribe<uint64_t>()
                            .open_with_attributes(attribute_verifier);

    ASSERT_THAT(service_open.has_value(), Eq(false));
    ASSERT_THAT(service_open.error(), Eq(PublishSubscribeOpenError::IncompatibleAttributes));
}

// BEGIN tests for customizable payload and user header type name
constexpr uint8_t CAPACITY = 100;
constexpr uint8_t ALIGNMENT = 16;
struct Payload {
    static constexpr const char* IOX2_TYPE_NAME = "Payload";
    int32_t x;
    double y;
};

struct DifferentPayloadWithSameTypeName {
    static constexpr const char* IOX2_TYPE_NAME = "Payload";
    int32_t x;
    double y;
};

struct PayloadWithSameTypeNameButDifferentSize {
    static constexpr const char* IOX2_TYPE_NAME = "Payload";
    int32_t x;
    double y;
    std::array<int32_t, CAPACITY> z;
};

struct alignas(ALIGNMENT) PayloadWithSameTypeNameButDifferentAlignment {
    static constexpr const char* IOX2_TYPE_NAME = "Payload";
    int32_t x;
    double y;
};

struct CustomHeader {
    static constexpr const char* IOX2_TYPE_NAME = "CustomHeader";
    uint64_t a;
    uint8_t b;
};

struct DifferentCustomHeaderWithSameTypeName {
    static constexpr const char* IOX2_TYPE_NAME = "CustomHeader";
    uint64_t a;
    uint8_t b;
};

struct CustomHeaderWithSameTypeNameButDifferentSize {
    static constexpr const char* IOX2_TYPE_NAME = "CustomHeader";
    uint64_t a;
    uint8_t b;
    std::array<uint8_t, CAPACITY> c;
};

struct alignas(ALIGNMENT) CustomHeaderWithSameTypeNameButDifferentAlignment {
    static constexpr const char* IOX2_TYPE_NAME = "CustomHeader";
    uint64_t a;
    uint8_t b;
};

namespace other {
struct Payload {
    static constexpr const char* IOX2_TYPE_NAME = "DifferentPayload";
    int32_t x;
    double y;
};

struct CustomHeader {
    static constexpr const char* IOX2_TYPE_NAME = "DifferentCustomHeader";
    uint64_t a;
    uint8_t b;
};
} // namespace other

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_with_set_payload_type_name_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<Payload>().create().value();
    auto sut_open = node.service_builder(service_name).template publish_subscribe<Payload>().open();
    ASSERT_TRUE(sut_open.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest,
           opening_existing_service_with_different_payload_but_same_set_payload_type_name_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<Payload>().create().value();
    auto sut_open =
        node.service_builder(service_name).template publish_subscribe<DifferentPayloadWithSameTypeName>().open();
    ASSERT_TRUE(sut_open.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_without_payload_type_name_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<Payload>().create().value();

    struct Payload {
        int32_t x;
        double y;
    };
    auto sut_open = node.service_builder(service_name).template publish_subscribe<Payload>().open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest,
           opening_existing_service_with_same_payload_but_different_payload_type_name_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<Payload>().create().value();

    auto sut_open = node.service_builder(service_name).template publish_subscribe<other::Payload>().open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_with_same_payload_type_name_but_different_size_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<Payload>().create().value();

    auto sut_open =
        node.service_builder(service_name).template publish_subscribe<PayloadWithSameTypeNameButDifferentSize>().open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest,
           opening_existing_service_with_same_payload_type_name_but_different_alignment_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name).template publish_subscribe<Payload>().create().value();

    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<PayloadWithSameTypeNameButDifferentAlignment>()
                        .open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_with_set_user_header_type_name_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name)
                          .template publish_subscribe<uint8_t>()
                          .template user_header<CustomHeader>()
                          .create()
                          .value();
    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<uint8_t>()
                        .template user_header<CustomHeader>()
                        .open();
    ASSERT_TRUE(sut_open.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest,
           opening_existing_service_with_different_header_but_same_set_user_header_type_name_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name)
                          .template publish_subscribe<uint8_t>()
                          .template user_header<CustomHeader>()
                          .create()
                          .value();
    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<uint8_t>()
                        .template user_header<DifferentCustomHeaderWithSameTypeName>()
                        .open();
    ASSERT_TRUE(sut_open.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_without_user_header_type_name_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name)
                          .template publish_subscribe<uint8_t>()
                          .template user_header<CustomHeader>()
                          .create()
                          .value();

    struct CustomHeader {
        uint64_t a;
        uint8_t b;
    };
    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<uint8_t>()
                        .template user_header<CustomHeader>()
                        .open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest,
           opening_existing_service_with_same_header_but_different_user_header_type_name_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name)
                          .template publish_subscribe<uint8_t>()
                          .template user_header<CustomHeader>()
                          .create()
                          .value();

    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<uint8_t>()
                        .template user_header<other::CustomHeader>()
                        .open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_with_same_header_type_but_different_size_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name)
                          .template publish_subscribe<uint8_t>()
                          .template user_header<CustomHeader>()
                          .create()
                          .value();

    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<uint8_t>()
                        .template user_header<CustomHeaderWithSameTypeNameButDifferentSize>()
                        .open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest, opening_existing_service_with_same_header_type_but_different_alignment_fails) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_create = node.service_builder(service_name)
                          .template publish_subscribe<uint8_t>()
                          .template user_header<CustomHeader>()
                          .create()
                          .value();

    auto sut_open = node.service_builder(service_name)
                        .template publish_subscribe<uint8_t>()
                        .template user_header<CustomHeaderWithSameTypeNameButDifferentAlignment>()
                        .open();
    ASSERT_FALSE(sut_open.has_value());
    EXPECT_EQ(sut_open.error(), PublishSubscribeOpenError::IncompatibleTypes);
}

TYPED_TEST(ServicePublishSubscribeTest, PayloadTypeNameIsSetToRustPendantForFixedSizeIntegersFloatsAndSlicesOfThem) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    {
        auto service = node.service_builder(service_name).template publish_subscribe<uint8_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u8"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<uint16_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u16"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<uint32_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u32"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u64"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<int8_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i8"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<int16_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i16"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<int32_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i32"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<int64_t>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i64"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<float>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("f32"));
    }
    {
        auto service = node.service_builder(service_name).template publish_subscribe<double>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("f64"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<uint8_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u8"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<uint16_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u16"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<uint32_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u32"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<uint64_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("u64"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<int8_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i8"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<int16_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i16"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<int32_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i32"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<int64_t>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("i64"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<float>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("f32"));
    }
    {
        auto service =
            node.service_builder(service_name).template publish_subscribe<bb::Slice<double>>().create().value();
        auto static_config = service.static_config();
        ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("f64"));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, PayloadTypeNameIsSetToInnerTypeNameIfProvided) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<bb::Slice<Payload>>().create().value();

    auto static_config = service.static_config();
    ASSERT_THAT(static_config.message_type_details().payload().type_name(), StrEq("Payload"));
}
// END tests for customizable payload and user header type name

TYPED_TEST(ServicePublishSubscribeTest, service_hash_is_unique_per_service) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto service_name_1 = iox2::testing::generate_service_name();
    const auto service_name_2 = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();

    auto service_1_create =
        node.service_builder(service_name_1).template publish_subscribe<uint64_t>().create().value();
    auto service_1_open = node.service_builder(service_name_1).template publish_subscribe<uint64_t>().open().value();
    auto service_2 = node.service_builder(service_name_2).template publish_subscribe<uint64_t>().create().value();

    ASSERT_THAT(service_1_create.service_hash().c_str(), StrEq(service_1_open.service_hash().c_str()));
    ASSERT_THAT(service_1_create.service_hash().c_str(), Not(StrEq(service_2.service_hash().c_str())));
}

TYPED_TEST(ServicePublishSubscribeTest, listing_all_subscribers_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_SUBSCRIBERS = 16;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name)
                   .template publish_subscribe<uint64_t>()
                   .max_subscribers(NUMBER_OF_SUBSCRIBERS)
                   .create()
                   .value();

    std::vector<iox2::Subscriber<SERVICE_TYPE, uint64_t, void>> subscribers;
    subscribers.reserve(NUMBER_OF_SUBSCRIBERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_SUBSCRIBERS; ++idx) {
        subscribers.push_back(sut.subscriber_builder().create().value());
    }

    std::vector<UniqueSubscriberId> subscriber_ids;
    subscriber_ids.reserve(NUMBER_OF_SUBSCRIBERS);
    sut.dynamic_config().list_subscribers([&](auto subscriber_details_view) -> auto {
        subscriber_ids.push_back(subscriber_details_view.subscriber_id());
        return CallbackProgression::Continue;
    });

    ASSERT_THAT(subscriber_ids.size(), Eq(NUMBER_OF_SUBSCRIBERS));
    for (auto& subscriber : subscribers) {
        auto iter = std::find(subscriber_ids.begin(), subscriber_ids.end(), subscriber.id());
        ASSERT_THAT(iter, Ne(subscriber_ids.end()));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, listing_all_subscribers_stops_on_request) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_SUBSCRIBERS = 13;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name)
                   .template publish_subscribe<uint64_t>()
                   .max_subscribers(NUMBER_OF_SUBSCRIBERS)
                   .create()
                   .value();

    std::vector<iox2::Subscriber<SERVICE_TYPE, uint64_t, void>> subscribers;
    subscribers.reserve(NUMBER_OF_SUBSCRIBERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_SUBSCRIBERS; ++idx) {
        subscribers.push_back(sut.subscriber_builder().create().value());
    }

    auto counter = 0;
    sut.dynamic_config().list_subscribers([&](auto) -> auto {
        counter++;
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

// NOLINTJUSTIFICATION The complexity comes from the expanded macros; without the expansions the function is quite readable
// NOLINTNEXTLINE(readability-function-size, readability-function-cognitive-complexity)
TYPED_TEST(ServicePublishSubscribeTest, subscriber_details_are_correct) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr auto HISTORY_REQUEST = 1;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().history_size(2).create().value();

    iox2::Subscriber<SERVICE_TYPE, uint64_t, void> subscriber =
        sut.subscriber_builder().history_request(HISTORY_REQUEST).create().value();

    auto counter = 0;
    sut.dynamic_config().list_subscribers([&](auto subscriber_details_view) -> auto {
        counter++;
        EXPECT_TRUE(subscriber_details_view.subscriber_id() == subscriber.id());
        EXPECT_TRUE(subscriber_details_view.node_id() == node.id());
        EXPECT_TRUE(subscriber_details_view.buffer_size() == subscriber.buffer_size());
        EXPECT_THAT(subscriber_details_view.history_request(), Eq(HISTORY_REQUEST));
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServicePublishSubscribeTest, subscriber_details_contain_the_port_name) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto port_name = PortName::create("subscriber_with_a_name").value();

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto subscriber = sut.subscriber_builder().name(port_name).create().value();

    auto counter = 0;
    sut.dynamic_config().list_subscribers([&](auto details_view) -> auto {
        counter++;
        EXPECT_THAT(details_view.subscriber_name().to_string().unchecked_access().c_str(),
                    StrEq(port_name.to_string().unchecked_access().c_str()));
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServicePublishSubscribeTest, listing_all_publishers_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_PUBLISHERS = 16;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name)
                   .template publish_subscribe<uint64_t>()
                   .max_publishers(NUMBER_OF_PUBLISHERS)
                   .create()
                   .value();

    std::vector<iox2::Publisher<SERVICE_TYPE, uint64_t, void>> publishers;
    publishers.reserve(NUMBER_OF_PUBLISHERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_PUBLISHERS; ++idx) {
        publishers.push_back(sut.publisher_builder().create().value());
    }

    std::vector<UniquePublisherId> publisher_ids;
    publisher_ids.reserve(NUMBER_OF_PUBLISHERS);
    sut.dynamic_config().list_publishers([&](auto publisher_details_view) -> auto {
        publisher_ids.push_back(publisher_details_view.publisher_id());
        return CallbackProgression::Continue;
    });

    ASSERT_THAT(publisher_ids.size(), Eq(NUMBER_OF_PUBLISHERS));
    for (auto& publisher : publishers) {
        auto iter = std::find(publisher_ids.begin(), publisher_ids.end(), publisher.id());
        ASSERT_THAT(iter, Ne(publisher_ids.end()));
    }
}

TYPED_TEST(ServicePublishSubscribeTest, listing_all_publishers_stops_on_request) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_PUBLISHERS = 13;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name)
                   .template publish_subscribe<uint64_t>()
                   .max_publishers(NUMBER_OF_PUBLISHERS)
                   .create()
                   .value();

    std::vector<iox2::Publisher<SERVICE_TYPE, uint64_t, void>> publishers;
    publishers.reserve(NUMBER_OF_PUBLISHERS);
    for (uint64_t idx = 0; idx < NUMBER_OF_PUBLISHERS; ++idx) {
        publishers.push_back(sut.publisher_builder().create().value());
    }

    auto counter = 0;
    sut.dynamic_config().list_publishers([&](auto) -> auto {
        counter++;
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_details_are_correct) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t INITIAL_MAX_SLICE_LEN = 5;

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<bb::Slice<uint64_t>>().create().value();

    iox2::Publisher<SERVICE_TYPE, bb::Slice<uint64_t>, void> publisher =
        sut.publisher_builder().initial_max_slice_len(INITIAL_MAX_SLICE_LEN).create().value();

    auto counter = 0;
    sut.dynamic_config().list_publishers([&](auto publisher_details_view) -> auto {
        counter++;
        EXPECT_TRUE(publisher_details_view.publisher_id() == publisher.id());
        EXPECT_TRUE(publisher_details_view.node_id() == node.id());
        EXPECT_TRUE(publisher_details_view.max_slice_len() == INITIAL_MAX_SLICE_LEN);
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_details_contain_the_port_name) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    const auto port_name = PortName::create("publisher_with_a_name").value();

    const auto service_name = iox2::testing::generate_service_name();
    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();
    auto publisher = sut.publisher_builder().name(port_name).create().value();

    auto counter = 0;
    sut.dynamic_config().list_publishers([&](auto details_view) -> auto {
        counter++;
        EXPECT_THAT(details_view.publisher_name().to_string().unchecked_access().c_str(),
                    StrEq(port_name.to_string().unchecked_access().c_str()));
        return CallbackProgression::Stop;
    });

    ASSERT_THAT(counter, Eq(1));
}

TYPED_TEST(ServicePublishSubscribeTest, only_max_publishers_can_be_created) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().max_publishers(1).create().value();
    auto publisher =
        bb::Optional<Publisher<SERVICE_TYPE, uint64_t, void>>(service.publisher_builder().create().value());

    auto failing_sut = service.publisher_builder().create();
    ASSERT_FALSE(failing_sut.has_value());

    publisher.reset();

    auto sut = service.publisher_builder().create();
    ASSERT_TRUE(sut.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest, only_max_subscribers_can_be_created) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().max_subscribers(1).create().value();
    auto subscriber =
        bb::Optional<Subscriber<SERVICE_TYPE, uint64_t, void>>(service.subscriber_builder().create().value());

    auto failing_sut = service.subscriber_builder().create();
    ASSERT_FALSE(failing_sut.has_value());

    subscriber.reset();

    auto sut = service.subscriber_builder().create();
    ASSERT_TRUE(sut.has_value());
}

TYPED_TEST(ServicePublishSubscribeTest, custom_user_header_type_details_override_is_applied) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr const char* HEADER_TYPE_NAME = "MyHeader";
    constexpr uint64_t HEADER_SIZE = 16;
    constexpr uint64_t HEADER_ALIGNMENT = 8;
    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service_builder = node.service_builder(service_name)
                               .template publish_subscribe<uint64_t>()
                               .template user_header<CustomHeaderMarker>();
    set_user_header_type_details(service_builder,
                                 TypeDetail(TypeVariant::FixedSize, HEADER_TYPE_NAME, HEADER_SIZE, HEADER_ALIGNMENT));
    auto service = service_builder.resume_build().create().value();

    auto user_header = service.static_config().message_type_details().user_header();
    ASSERT_THAT(user_header.variant(), Eq(TypeVariant::FixedSize));
    ASSERT_THAT(user_header.type_name(), StrEq(HEADER_TYPE_NAME));
    ASSERT_THAT(user_header.size(), Eq(HEADER_SIZE));
    ASSERT_THAT(user_header.alignment(), Eq(HEADER_ALIGNMENT));
}

TYPED_TEST(ServicePublishSubscribeTest, custom_payload_type_details_override_is_applied) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr const char* PAYLOAD_TYPE_NAME = "MyType";
    constexpr uint64_t PAYLOAD_SIZE = 12;
    constexpr uint64_t PAYLOAD_ALIGNMENT = 8;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service_builder =
        node.service_builder(service_name).template publish_subscribe<bb::Slice<CustomPayloadMarker>>();
    set_payload_type_details(service_builder,
                             TypeDetail(TypeVariant::FixedSize, PAYLOAD_TYPE_NAME, PAYLOAD_SIZE, PAYLOAD_ALIGNMENT));
    auto service = service_builder.resume_build().create().value();

    auto payload = service.static_config().message_type_details().payload();

    ASSERT_THAT(payload.variant(), Eq(TypeVariant::FixedSize));
    ASSERT_THAT(payload.type_name(), StrEq(PAYLOAD_TYPE_NAME));
    ASSERT_THAT(payload.size(), Eq(PAYLOAD_SIZE));
    ASSERT_THAT(payload.alignment(), Eq(PAYLOAD_ALIGNMENT));
}

// NOLINTBEGIN(readability-function-cognitive-complexity), false positive caused by ASSERT_THAT
TYPED_TEST(ServicePublishSubscribeTest, custom_header_payload_marker_send_receive_works) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr const char* HEADER_TYPE_NAME = "MyHeader";
    constexpr uint64_t HEADER_SIZE = 16;
    constexpr uint64_t HEADER_ALIGNMENT = 8;
    constexpr uint8_t HEADER_BASE_VALUE = 100;
    constexpr const char* PAYLOAD_TYPE_NAME = "MyType";
    constexpr uint64_t PAYLOAD_SIZE = 16;
    constexpr uint64_t PAYLOAD_ALIGNMENT = 8;
    constexpr uint8_t PAYLOAD_BASE_VALUE = 1;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service_builder = node.service_builder(service_name)
                               .template publish_subscribe<bb::Slice<CustomPayloadMarker>>()
                               .template user_header<CustomHeaderMarker>();

    set_user_header_type_details(service_builder,
                                 TypeDetail(TypeVariant::FixedSize, HEADER_TYPE_NAME, HEADER_SIZE, HEADER_ALIGNMENT));
    set_payload_type_details(service_builder,
                             TypeDetail(TypeVariant::FixedSize, PAYLOAD_TYPE_NAME, PAYLOAD_SIZE, PAYLOAD_ALIGNMENT));

    auto service = service_builder.resume_build().create().value();

    auto sut_publisher = service.publisher_builder().initial_max_slice_len(1).create().value();
    auto sut_subscriber = service.subscriber_builder().create().value();

    // Publisher: populate the payload and header, then send.
    auto send_sample = sut_publisher.loan_slice_uninit(1).value();
    auto send_payload = send_sample.payload_mut();
    ASSERT_THAT(send_payload.number_of_bytes(), Eq(PAYLOAD_SIZE));
    for (uint64_t i = 0; i < PAYLOAD_SIZE; ++i) {
        // NOLINTNEXTLINE(cppcoreguidelines-pro-bounds-avoid-unchecked-container-access) bounds are checked
        send_payload[i].value = static_cast<uint8_t>(PAYLOAD_BASE_VALUE + i);
    }
    auto& send_header = send_sample.template user_header_mut<std::array<uint8_t, HEADER_SIZE>>();
    for (uint64_t i = 0; i < HEADER_SIZE; ++i) {
        send_header.at(i) = static_cast<uint8_t>(HEADER_BASE_VALUE + i);
    }

    send(assume_init(std::move(send_sample))).value();

    // Subscriber: verify the received payload and header bytes.
    auto recv_result = sut_subscriber.receive().value();
    ASSERT_TRUE(recv_result.has_value());

    auto recv_sample = std::move(recv_result.value());
    auto recv_payload = recv_sample.payload();
    ASSERT_THAT(recv_payload.number_of_bytes(), Eq(PAYLOAD_SIZE));
    for (uint64_t i = 0; i < PAYLOAD_SIZE; ++i) {
        // NOLINTNEXTLINE(cppcoreguidelines-pro-bounds-avoid-unchecked-container-access) bounds are checked
        ASSERT_THAT(recv_payload[i].value, Eq(static_cast<uint8_t>(PAYLOAD_BASE_VALUE + i)));
    }
    const auto& recv_header = recv_sample.template user_header<std::array<uint8_t, HEADER_SIZE>>();
    for (uint64_t i = 0; i < HEADER_SIZE; ++i) {
        ASSERT_THAT(recv_header.at(i), Eq(static_cast<uint8_t>(HEADER_BASE_VALUE + i)));
    }
}
// NOLINTEND(readability-function-cognitive-complexity)

TYPED_TEST(ServicePublishSubscribeTest, port_names_can_be_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    const auto publisher_name = PortName::create("hypnotoad").value();
    const auto subscriber_name = PortName::create("brainslug").value();

    auto publisher = service.publisher_builder().name(publisher_name).create().value();
    auto subscriber = service.subscriber_builder().name(subscriber_name).create().value();

    ASSERT_THAT(publisher.name().to_string(), publisher_name.to_string());
    ASSERT_THAT(subscriber.name().to_string(), subscriber_name.to_string());
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_applies_max_loaned_samples) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint8_t MAX_LOANEN_SAMPLE_SMALL = 1;
    constexpr uint8_t MAX_LOANEN_SAMPLE_LARGE = 100;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto publisher_1 = service.publisher_builder().max_loaned_samples(MAX_LOANEN_SAMPLE_SMALL).create().value();
    ASSERT_THAT(publisher_1.max_loaned_samples(), Eq(MAX_LOANEN_SAMPLE_SMALL));

    auto publisher_100 = service.publisher_builder().max_loaned_samples(MAX_LOANEN_SAMPLE_LARGE).create().value();
    ASSERT_THAT(publisher_100.max_loaned_samples(), Eq(MAX_LOANEN_SAMPLE_LARGE));
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_applies_allocation_strategy) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint8_t MAX_PUBLISHERS = 4;
    using ValueType = uint8_t;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name)
                       .template publish_subscribe<bb::Slice<ValueType>>()
                       .max_publishers(MAX_PUBLISHERS)
                       .create()
                       .value();

    auto publisher_default = service.publisher_builder().create().value();
    ASSERT_THAT(publisher_default.allocation_strategy(), Eq(AllocationStrategy::Static));

    auto publisher_best_fit =
        service.publisher_builder().allocation_strategy(AllocationStrategy::BestFit).create().value();
    ASSERT_THAT(publisher_best_fit.allocation_strategy(), Eq(AllocationStrategy::BestFit));

    auto publisher_power_of_two =
        service.publisher_builder().allocation_strategy(AllocationStrategy::PowerOfTwo).create().value();
    ASSERT_THAT(publisher_power_of_two.allocation_strategy(), Eq(AllocationStrategy::PowerOfTwo));

    auto publisher_static =
        service.publisher_builder().allocation_strategy(AllocationStrategy::Static).create().value();
    ASSERT_THAT(publisher_static.allocation_strategy(), Eq(AllocationStrategy::Static));
}

TYPED_TEST(ServicePublishSubscribeTest, service_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_PUBLISHERS = 5;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().max_publishers(NUMBER_OF_PUBLISHERS);
    auto sut_with_user_header = node.service_builder(service_name)
                                    .template publish_subscribe<uint64_t>()
                                    .template user_header<uint64_t>()
                                    .max_publishers(NUMBER_OF_PUBLISHERS);
}

TYPED_TEST(ServicePublishSubscribeTest, service_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;
    constexpr uint64_t NUMBER_OF_PUBLISHERS = 5;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto builder =
        node.service_builder(service_name).template publish_subscribe<uint64_t>().max_publishers(NUMBER_OF_PUBLISHERS);
    auto sut = node.service_builder(service_name).template publish_subscribe<uint64_t>();
    sut = std::move(builder);

    auto service = std::move(sut).create().value();
    ASSERT_THAT(service.static_config().max_publishers(), Eq(NUMBER_OF_PUBLISHERS));
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut = service.publisher_builder().name(PortName::create("hypnotoad").value());
}

TYPED_TEST(ServicePublishSubscribeTest, publisher_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    const auto publisher_name = PortName::create("hypnotoad").value();
    auto builder = service.publisher_builder().name(publisher_name);
    auto sut = service.publisher_builder();
    sut = std::move(builder);
    auto publisher = std::move(sut).create().value();

    ASSERT_THAT(publisher.name().to_string(), publisher_name.to_string());
}

TYPED_TEST(ServicePublishSubscribeTest, subscriber_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    auto sut = service.subscriber_builder().name(PortName::create("brainslug").value());
}

TYPED_TEST(ServicePublishSubscribeTest, subscriber_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto service_name = iox2::testing::generate_service_name();

    auto node = NodeBuilder().create<SERVICE_TYPE>().value();
    auto service = node.service_builder(service_name).template publish_subscribe<uint64_t>().create().value();

    const auto subscriber_name = PortName::create("brainslug").value();
    auto builder = service.subscriber_builder().name(subscriber_name);
    auto sut = service.subscriber_builder();
    sut = std::move(builder);
    auto subscriber = std::move(sut).create().value();

    ASSERT_THAT(subscriber.name().to_string(), subscriber_name.to_string());
}

} // namespace
