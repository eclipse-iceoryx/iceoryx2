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

#ifndef IOX2_USER_TRIGGER_ERROR_HPP
#define IOX2_USER_TRIGGER_ERROR_HPP

#include <cstdint>

namespace iox2 {
/// Defines the failures that can occur when a [`UserTrigger`] is created with
/// [`Node::create_user_trigger()`].
enum class UserTriggerCreateError : uint8_t {
    /// The process or the system ran out of the resources a [`UserTrigger`] requires.
    InsufficientResources,
    /// An unexpected failure occurred.
    InternalError,
};

/// Defines the failures that can occur in [`UserTrigger::notify()`].
enum class UserTriggerNotifyError : uint8_t {
    /// An unexpected failure occurred.
    InternalError,
};

/// Defines the failures that can occur in [`UserTrigger::reset()`].
enum class UserTriggerResetError : uint8_t {
    /// An unexpected failure occurred.
    InternalError,
};

} // namespace iox2

#endif
