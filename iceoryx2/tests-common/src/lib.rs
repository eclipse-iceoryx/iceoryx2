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

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;
extern crate iceoryx2_bb_loggers;

pub mod attribute_tests;
pub mod default_name_generator_tests;
#[cfg(feature = "dev_permissions")]
pub mod dev_permissions_tests;
pub mod node_builder_internal_api_tests;
pub mod node_name_tests;
pub mod port_name_tests;
pub mod service_event_thread_safety_tests;
pub mod service_marker_tests;
pub mod service_publish_subscribe_thread_safety_tests;
pub mod service_request_response_thread_safety_tests;
pub mod service_static_config_tests;
pub mod time_controller_tests;
pub mod unique_id_generator_tests;
