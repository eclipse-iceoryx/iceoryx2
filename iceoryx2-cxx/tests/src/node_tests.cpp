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

#include "iox2/node.hpp"
#include "iox2/node_name.hpp"
#include "iox2/unique_node_id.hpp"

#include <vector>

#include "test.hpp"

namespace {
using namespace iox2;

template <typename T>
class NodeTest : public ::testing::Test {
  public:
    static constexpr ServiceType TYPE = T::TYPE;
};

TYPED_TEST_SUITE(NodeTest, iox2_testing::ServiceTypes, );

TYPED_TEST(NodeTest, node_name_is_applied) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    const auto* name_value = "First time we met, I saw the ocean, it was wet!";
    auto node_name = NodeName::create(name_value).value();

    auto sut = NodeBuilder().name(node_name).create<SERVICE_TYPE>().value();
    ASSERT_THAT(sut.name().to_string(), Eq(node_name.to_string()));
}

TYPED_TEST(NodeTest, created_nodes_can_be_listed) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto node_name_1 = NodeName::create("Nala does not like water.").value();
    auto node_name_2 = NodeName::create("Nala does not like paprika.").value();

    {
        auto sut_1 = NodeBuilder().name(node_name_1).create<SERVICE_TYPE>().value();
        auto sut_2 = NodeBuilder().name(node_name_2).create<SERVICE_TYPE>().value();

        std::vector<NodeName> nodes;
        auto result = Node<SERVICE_TYPE>::list(Config::global_config(), [&](auto node_state) -> auto {
            node_state.alive([&](auto& view) -> auto { nodes.push_back(view.details()->name()); });
            return CallbackProgression::Continue;
        });
        ASSERT_TRUE(result.has_value());

        auto contains = [&](const NodeName& name) -> auto {
            // NOLINTNEXTLINE(readability-use-anyofallof), not yet supported in all compilers
            for (const auto& node : nodes) {
                if (node.to_string() == name.to_string()) {
                    return true;
                }
            }
            return false;
        };

        ASSERT_TRUE(contains(node_name_1));
        ASSERT_TRUE(contains(node_name_2));
    }

    uint64_t counter = 0;
    auto result = Node<SERVICE_TYPE>::list(Config::global_config(), [&](const auto&) -> auto {
        counter++;
        return CallbackProgression::Continue;
    });
    ASSERT_TRUE(result.has_value());
    ASSERT_THAT(counter, Eq(0));
}

TYPED_TEST(NodeTest, signal_handling_mode_can_be_set) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto sut_1 = NodeBuilder().signal_handling_mode(SignalHandlingMode::Disabled).create<SERVICE_TYPE>().value();
    auto sut_2 = NodeBuilder()
                     .signal_handling_mode(SignalHandlingMode::HandleTerminationRequests)
                     .create<SERVICE_TYPE>()
                     .value();

    ASSERT_THAT(sut_1.signal_handling_mode(), Eq(SignalHandlingMode::Disabled));
    ASSERT_THAT(sut_2.signal_handling_mode(), Eq(SignalHandlingMode::HandleTerminationRequests));
}

TYPED_TEST(NodeTest, node_id_is_unique) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto sut_1 = NodeBuilder().create<SERVICE_TYPE>().value();
    auto sut_2 = NodeBuilder().create<SERVICE_TYPE>().value();

    auto id_1 = sut_1.id();
    auto id_1_1 = sut_1.id();
    auto id_2 = sut_2.id();

    ASSERT_THAT(id_1, Eq(id_1_1));
    ASSERT_THAT(id_2, Ne(id_1));
    ASSERT_THAT(id_1.template pid<SERVICE_TYPE>().value(), Eq(id_2.template pid<SERVICE_TYPE>().value()));
}

TYPED_TEST(NodeTest, executable_name_can_be_set_with_testing_api) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto executable_name = iox2::bb::FileName::create("praise-hypnotoad").value();
    auto sut = NodeBuilder();
    iox2::testing::set_executable(sut, executable_name);
    auto node = std::move(sut).create<SERVICE_TYPE>().value();

    auto found = false;
    auto result = Node<SERVICE_TYPE>::list(Config::global_config(), [&](auto node_state) -> auto {
        node_state.alive([&](auto& view) -> auto {
            if (view.id() == node.id()) {
                ASSERT_THAT(view.details()->executable().as_string().unchecked_access().c_str(),
                            StrEq(executable_name.as_string().unchecked_access().c_str()));
                found = true;
            }
        });
        return CallbackProgression::Continue;
    });
    ASSERT_TRUE(result.has_value());
    ASSERT_THAT(found, Eq(true));
}

TYPED_TEST(NodeTest, node_builder_can_be_dropped_without_create) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    auto node_name = NodeName::create("Nala never finishes what she starts.").value();

    auto sut = NodeBuilder().name(node_name);
}

TYPED_TEST(NodeTest, node_builder_can_be_moved) {
    IOX2_TESTING_SKIP_IF_NOT_BUILTIN_SERVICE_TYPE

    constexpr ServiceType SERVICE_TYPE = TestFixture::TYPE;

    auto node_name = NodeName::create("Nala moves on.").value();

    auto builder = NodeBuilder().name(node_name);
    auto sut = NodeBuilder();
    sut = std::move(builder);

    auto node = std::move(sut).create<SERVICE_TYPE>().value();
    ASSERT_THAT(node.name().to_string(), Eq(node_name.to_string()));
}
} // namespace
