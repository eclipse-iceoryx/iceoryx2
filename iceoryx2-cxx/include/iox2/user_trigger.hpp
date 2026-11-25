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

#ifndef IOX2_USER_TRIGGER_HPP
#define IOX2_USER_TRIGGER_HPP

#include "iox2/bb/expected.hpp"
#include "iox2/internal/iceoryx2.hpp"
#include "iox2/service_type.hpp"
#include "iox2/user_trigger_error.hpp"

namespace iox2 {
/// Wakes up a [`WaitSet`] from any thread of the process. It is created with
/// [`Node::create_user_trigger()`] and attached with [`WaitSet::attach_notification()`].
/// Every [`UserTrigger::notify()`] wakes up the [`WaitSet`] until [`UserTrigger::reset()`]
/// consumes the notifications. Notifications are not counted, any number of them before a
/// reset is reported as one.
template <ServiceType>
class UserTrigger {
  public:
    UserTrigger(UserTrigger&& rhs) noexcept;
    auto operator=(UserTrigger&& rhs) noexcept -> UserTrigger&;
    ~UserTrigger();

    UserTrigger(const UserTrigger&) = delete;
    auto operator=(const UserTrigger&) -> UserTrigger& = delete;

    /// Wakes up every [`WaitSet`] the [`UserTrigger`] is attached to, until it is reset with
    /// [`UserTrigger::reset()`]. Notifying an already notified [`UserTrigger`] succeeds.
    auto notify() const -> bb::Expected<void, UserTriggerNotifyError>;

    /// Consumes all notifications. Returns true when the [`UserTrigger`] was notified since
    /// the last reset, otherwise false.
    auto reset() const -> bb::Expected<bool, UserTriggerResetError>;

  private:
    template <ServiceType>
    friend class Node;
    template <ServiceType>
    friend class WaitSet;

    explicit UserTrigger(iox2_user_trigger_h handle);
    void drop();

    iox2_user_trigger_h m_handle = nullptr;
};

template <ServiceType S>
inline UserTrigger<S>::UserTrigger(iox2_user_trigger_h handle)
    : m_handle { handle } {
}

template <ServiceType S>
inline UserTrigger<S>::UserTrigger(UserTrigger&& rhs) noexcept {
    *this = std::move(rhs);
}

template <ServiceType S>
inline auto UserTrigger<S>::operator=(UserTrigger&& rhs) noexcept -> UserTrigger& {
    if (this != &rhs) {
        drop();
        m_handle = rhs.m_handle;
        rhs.m_handle = nullptr;
    }

    return *this;
}

template <ServiceType S>
inline UserTrigger<S>::~UserTrigger() {
    drop();
}

template <ServiceType S>
inline void UserTrigger<S>::drop() {
    if (m_handle != nullptr) {
        iox2_user_trigger_drop(m_handle);
        m_handle = nullptr;
    }
}

template <ServiceType S>
inline auto UserTrigger<S>::notify() const -> bb::Expected<void, UserTriggerNotifyError> {
    auto result = iox2_user_trigger_notify(&m_handle);
    if (result == IOX2_OK) {
        return {};
    }

    return bb::err(bb::into<UserTriggerNotifyError>(result));
}

template <ServiceType S>
inline auto UserTrigger<S>::reset() const -> bb::Expected<bool, UserTriggerResetError> {
    bool was_notified = false;
    auto result = iox2_user_trigger_reset(&m_handle, &was_notified);
    if (result == IOX2_OK) {
        return was_notified;
    }

    return bb::err(bb::into<UserTriggerResetError>(result));
}
} // namespace iox2

#endif
