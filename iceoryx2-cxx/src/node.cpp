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
#include "iox2/bb/expected.hpp"
#include "iox2/bb/into.hpp"
#include "iox2/internal/callback_context.hpp"
#include "iox2/internal/iceoryx2.hpp"
#include "iox2/messaging_pattern.hpp"
#include "iox2/node_failure_enums.hpp"

namespace iox2 {
template <ServiceType T>
Node<T>::Node(iox2_node_h handle)
    : m_handle { handle } {
}

template <ServiceType T>
Node<T>::Node(Node&& rhs) noexcept
    : m_handle { rhs.m_handle } {
    rhs.m_handle = nullptr;
}

template <ServiceType T>
auto Node<T>::operator=(Node&& rhs) noexcept -> Node& {
    if (this != &rhs) {
        drop();
        m_handle = rhs.m_handle;
        rhs.m_handle = nullptr;
    }

    return *this;
}

template <ServiceType T>
Node<T>::~Node() {
    drop();
}

template <ServiceType T>
auto Node<T>::signal_handling_mode() const -> SignalHandlingMode {
    return iox2::bb::into<SignalHandlingMode>(static_cast<int>(iox2_node_signal_handling_mode(&m_handle)));
}

template <ServiceType T>
auto Node<T>::name() const -> NodeNameView {
    const auto* node_name_ptr = iox2_node_name(&m_handle);
    return NodeNameView { node_name_ptr };
}

template <ServiceType T>
auto Node<T>::config() const -> ConfigView {
    const auto* config_ptr = iox2_node_config(&m_handle);
    return ConfigView { config_ptr };
}

template <ServiceType T>
auto Node<T>::id() const -> UniqueNodeId {
    const auto* node_id_ptr = iox2_unique_node_id(&m_handle, iox2::bb::into<iox2_service_type_e>(T));
    iox2_unique_node_id_h node_id_handle = nullptr;
    iox2_unique_node_id_clone_from_ptr(nullptr, node_id_ptr, &node_id_handle);
    return UniqueNodeId(node_id_handle);
}

template <ServiceType T>
auto Node<T>::wait(iox2::bb::Duration cycle_time) const -> iox2::bb::Expected<void, NodeWaitFailure> {
    auto result = iox2_node_wait(&m_handle, cycle_time.as_secs(), cycle_time.subsec_nanos());
    if (result == IOX2_OK) {
        return {};
    }
    return iox2::bb::err(iox2::bb::into<NodeWaitFailure>(result));
}

template <ServiceType T>
auto Node<T>::service_builder(const ServiceName& name) const -> ServiceBuilder<T> {
    return ServiceBuilder<T> { &m_handle, name.as_view().m_ptr };
}

template <ServiceType T>
auto Node<T>::waitset_builder() const -> WaitSetBuilder<T> {
    auto* handle = iox2_node_waitset_builder(&m_handle, nullptr);
    return WaitSetBuilder<T>(handle);
}

template <ServiceType T>
auto Node<T>::create_user_trigger() const -> bb::Expected<UserTrigger<T>, UserTriggerCreateError> {
    iox2_user_trigger_h handle {};
    auto result = iox2_node_create_user_trigger(&m_handle, nullptr, &handle);
    if (result == IOX2_OK) {
        return UserTrigger<T>(handle);
    }

    return bb::err(bb::into<UserTriggerCreateError>(result));
}

template <ServiceType T>
auto Node<T>::list(ConfigView config, const iox2::bb::StaticFunction<CallbackProgression(NodeState<T>)>& callback)
    -> bb::Expected<void, NodeListFailure> {
    auto ctx = internal::ctx(callback);

    const auto ret_val = iox2_node_list(
        iox2::bb::into<iox2_service_type_e>(T), config.m_ptr, internal::list_callback<T>, static_cast<void*>(&ctx));

    if (ret_val == IOX2_OK) {
        return {};
    }

    return bb::err(bb::into<NodeListFailure>(ret_val));
}

template <ServiceType T>
auto Node<T>::try_cleanup_dead_nodes() -> CleanupState {
    iox2_cleanup_state_t cleanup_state {};

    iox2_node_try_cleanup_dead_nodes(&m_handle, &cleanup_state);

    CleanupState ret_val {};
    ret_val.cleanups = cleanup_state.cleanups;
    ret_val.failed_cleanups = cleanup_state.failed_cleanups;
    return ret_val;
}

template <ServiceType T>
auto Node<T>::blocking_cleanup_dead_nodes(iox2::bb::Duration timeout) -> CleanupState {
    iox2_cleanup_state_t cleanup_state {};

    iox2_node_blocking_cleanup_dead_nodes(&m_handle, &cleanup_state, timeout.as_secs(), timeout.subsec_nanos());

    CleanupState ret_val {};
    ret_val.cleanups = cleanup_state.cleanups;
    ret_val.failed_cleanups = cleanup_state.failed_cleanups;
    return ret_val;
}

template <ServiceType T>
auto Node<T>::force_remove_service(const iox2::ServiceName& name, const iox2::MessagingPattern messaging_pattern) const
    -> iox2::bb::Expected<bool, ServiceRemoveError> {
    auto service_removed = false;
    auto result = iox2_node_force_remove_service(
        &m_handle, name.as_view().m_ptr, iox2::bb::into<iox2_messaging_pattern_e>(messaging_pattern), &service_removed);

    if (result == IOX2_OK) {
        return service_removed;
    }

    return iox2::bb::err(iox2::bb::into<ServiceRemoveError>(static_cast<iox2_service_remove_error_e>(result)));
}

template <ServiceType T>
void Node<T>::drop() {
    if (m_handle != nullptr) {
        iox2_node_drop(m_handle);
        m_handle = nullptr;
    }
}

NodeBuilder::NodeBuilder()
    : m_handle { iox2_node_builder_new(nullptr) } {
}

void NodeBuilder::drop() {
    if (m_handle != nullptr) {
        iox2_node_builder_drop(m_handle);
        m_handle = nullptr;
    }
}

NodeBuilder::NodeBuilder(NodeBuilder&& rhs) noexcept {
    *this = std::move(rhs);
}

auto NodeBuilder::operator=(NodeBuilder&& rhs) noexcept -> NodeBuilder& {
    if (this != &rhs) {
        drop();
        m_handle = rhs.m_handle;
        rhs.m_handle = nullptr;
        m_name = std::move(rhs.m_name);
        m_config = std::move(rhs.m_config);
        m_signal_handling_mode = std::move(rhs.m_signal_handling_mode);
    }

    return *this;
}

NodeBuilder::~NodeBuilder() {
    drop();
}

template <ServiceType T>
auto NodeBuilder::create() && -> bb::Expected<Node<T>, NodeCreationFailure> {
    if (m_name.has_value()) {
        const auto* name_ptr = iox2_cast_node_name_ptr(m_name->m_handle);
        iox2_node_builder_set_name(&m_handle, name_ptr);
    }

    if (m_config.has_value()) {
        iox2_node_builder_set_config(&m_handle, &m_config.value().m_handle);
    }

    if (m_signal_handling_mode.has_value()) {
        iox2_node_builder_set_signal_handling_mode(
            &m_handle, bb::into<iox2_signal_handling_mode_e>(m_signal_handling_mode.value()));
    }

    iox2_node_h node_handle {};
    const auto ret_val =
        iox2_node_builder_create(m_handle, nullptr, iox2::bb::into<iox2_service_type_e>(T), &node_handle);
    m_handle = nullptr;

    if (ret_val == IOX2_OK) {
        return Node<T> { node_handle };
    }

    return bb::err(iox2::bb::into<NodeCreationFailure>(ret_val));
}

template class Node<ServiceType::Ipc>;
template class Node<ServiceType::Local>;

template auto NodeBuilder::create() && -> iox2::bb::Expected<Node<ServiceType::Ipc>, NodeCreationFailure>;
template auto NodeBuilder::create() && -> iox2::bb::Expected<Node<ServiceType::Local>, NodeCreationFailure>;

} // namespace iox2
