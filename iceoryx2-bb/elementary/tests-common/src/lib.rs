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

extern crate iceoryx2_bb_loggers;

pub mod alignment_tests;
pub mod allocator;
pub mod bump_allocator_tests;
pub mod code_style_tests;
pub mod cyclic_tagger_tests;
pub mod epoch_tests;
pub mod generation_tests;
pub mod math_tests;
pub mod owning_ptr_tests;
pub mod package_version_tests;
pub mod relocatable_ptr_tests;
pub mod scope_guard_tests;
pub mod unique_id_tests;
