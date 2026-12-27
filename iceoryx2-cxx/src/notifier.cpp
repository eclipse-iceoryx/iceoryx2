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

#include "iox2/notifier.hpp"
#include "iox2/internal/callback_context.hpp"

namespace iox2 {
template <ServiceType S>
Notifier<S>::Notifier(iox2_notifier_h handle)
    : m_handle { handle } {
}

template <ServiceType S>
Notifier<S>::Notifier(Notifier&& rhs) noexcept {
    *this = std::move(rhs);
}

template <ServiceType S>
auto Notifier<S>::operator=(Notifier&& rhs) noexcept -> Notifier& {
    if (this != &rhs) {
        drop();
        m_handle = rhs.m_handle;
        rhs.m_handle = nullptr;
    }

    return *this;
}

template <ServiceType S>
Notifier<S>::~Notifier() {
    drop();
}

template <ServiceType S>
auto Notifier<S>::id() const -> UniqueNotifierId {
    iox2_unique_notifier_id_h id_handle = nullptr;

    iox2_notifier_id(&m_handle, nullptr, &id_handle);
    return UniqueNotifierId { id_handle };
}

template <ServiceType S>
auto Notifier<S>::name() const -> PortNameView {
    const auto* port_name_ptr = iox2_notifier_name(&m_handle);
    return PortNameView::from_native_ptr(port_name_ptr);
}

template <ServiceType S>
auto Notifier<S>::notify() const -> bb::Expected<size_t, NotifierNotifyError> {
    size_t number_of_notified_listeners = 0;
    auto result = iox2_notifier_notify(&m_handle, &number_of_notified_listeners);

    if (result == IOX2_OK) {
        return number_of_notified_listeners;
    }

    return bb::err(bb::into<NotifierNotifyError>(result));
}

template <ServiceType S>
auto Notifier<S>::notify_with_custom_event_id(EventId event_id) const -> bb::Expected<size_t, NotifierNotifyError> {
    size_t number_of_notified_listeners = 0;
    auto result =
        iox2_notifier_notify_with_custom_event_id(&m_handle, &event_id.m_value, &number_of_notified_listeners);

    if (result == IOX2_OK) {
        return number_of_notified_listeners;
    }

    return bb::err(bb::into<NotifierNotifyError>(result));
}

template <ServiceType S>
void Notifier<S>::for_each_listener(
    const bb::StaticFunction<CallbackProgression(MonofierView, ListenerDetailsView)>& callback) const {
    auto ctx = internal::ctx(callback);
    auto trampoline = [](iox2_callback_context context,
                         iox2_monofier_ptr monofier,
                         iox2_listener_details_ptr details) -> iox2_callback_progression_e {
        auto* callback_context =
            internal::ctx_cast<bb::StaticFunction<CallbackProgression(MonofierView, ListenerDetailsView)>>(context);
        return bb::into<iox2_callback_progression_e>(
            callback_context->value()(MonofierView(monofier), ListenerDetailsView(details)));
    };
    iox2_notifier_for_each_listener(&m_handle, trampoline, &ctx);
}

template <ServiceType S>
auto Notifier<S>::notify_single_listener(const ListenerKey& key) const -> bb::Expected<void, NotifierNotifyError> {
    if (key.m_handle == nullptr) {
        return bb::err(NotifierNotifyError::InvalidListenerKey);
    }
    auto result = iox2_notifier_notify_single_listener(&m_handle, &key.m_handle);
    if (result == IOX2_OK) {
        return {};
    }
    return bb::err(bb::into<NotifierNotifyError>(result));
}

template <ServiceType S>
auto Notifier<S>::notify_single_listener_with_custom_event_id(const ListenerKey& key, EventId event_id) const
    -> bb::Expected<void, NotifierNotifyError> {
    if (key.m_handle == nullptr) {
        return bb::err(NotifierNotifyError::InvalidListenerKey);
    }
    auto result =
        iox2_notifier_notify_single_listener_with_custom_event_id(&m_handle, &key.m_handle, &event_id.m_value);
    if (result == IOX2_OK) {
        return {};
    }
    return bb::err(bb::into<NotifierNotifyError>(result));
}

template <ServiceType S>
auto Notifier<S>::deadline() const -> bb::Optional<iox2::bb::Duration> {
    uint64_t seconds = 0;
    uint32_t nanoseconds = 0;

    if (iox2_notifier_deadline(&m_handle, &seconds, &nanoseconds)) {
        return { iox2::bb::Duration::from_secs(seconds) + iox2::bb::Duration::from_nanos(nanoseconds) };
    }

    return bb::NULLOPT;
}

template <ServiceType S>
void Notifier<S>::drop() {
    if (m_handle != nullptr) {
        iox2_notifier_drop(m_handle);
        m_handle = nullptr;
    }
}

template class Notifier<ServiceType::Ipc>;
template class Notifier<ServiceType::Local>;
} // namespace iox2
