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

#ifndef IOX2_FLATBUFFER_SCHEMA_COMPATIBILITY_CHECK_HPP
#define IOX2_FLATBUFFER_SCHEMA_COMPATIBILITY_CHECK_HPP

#include <cstdint>

namespace iox2 {
/// Which check to perform for the schema source compatibility verification.
enum class FlatbufferSchemaCompatibilityCheck : uint8_t {
    /// The source files must match exactly.
    Exact,
    /// The root types must match. This can be used for schema evolution.
    RootType,
};
} // namespace iox2

#endif // IOX2_FLATBUFFER_SCHEMA_COMPATIBILITY_CHECK_HPP
