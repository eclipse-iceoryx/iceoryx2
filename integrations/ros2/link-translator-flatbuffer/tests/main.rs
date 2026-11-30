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

mod compile_tests;
mod decode_tests;
mod encode_tests;
mod foxglove_tests;
mod overlay_tests;
mod schemas;
mod testing;
mod translator_tests;
mod validation_tests;

iceoryx2_bb_testing::test_harness!();
