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

#![no_std]

#[path = "../binding/reflection_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
mod reflection_generated;

/// `namespace generated;` (`reflection.fbs` of google/flatbuffers at the crate's tag)
pub mod generated {
    pub use super::reflection_generated::reflection::*;
}
