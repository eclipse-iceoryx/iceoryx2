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

//! The binary schemas and their Rust bindings Must be generated before running tests.

pub const ARRAYS: &[u8] = include_bytes!("arrays.bfbs");
pub const CHANNEL_FLOAT32: &[u8] = include_bytes!("channel_float32.bfbs");
pub const CHANNEL_FLOAT32_MISMATCHED: &[u8] = include_bytes!("channel_float32_mismatched.bfbs");
pub const HEADER: &[u8] = include_bytes!("header.bfbs");
pub const HEADER_MISMATCHED: &[u8] = include_bytes!("header_mismatched.bfbs");
pub const HEADER_RENAMED: &[u8] = include_bytes!("header_renamed.bfbs");
pub const HEADER_STRUCT: &[u8] = include_bytes!("header_struct.bfbs");
pub const JOINT_STATE: &[u8] = include_bytes!("joint_state.bfbs");
pub const JOINT_STATE_FLAT: &[u8] = include_bytes!("joint_state_flat.bfbs");
pub const MULTI_ARRAY_DIMENSION: &[u8] = include_bytes!("multi_array_dimension.bfbs");
pub const NO_SUCH_MESSAGE: &[u8] = include_bytes!("no_such_message.bfbs");
pub const POINT_CLOUD: &[u8] = include_bytes!("point_cloud.bfbs");
pub const POSE_ARRAY: &[u8] = include_bytes!("pose_array.bfbs");
pub const POSE_ARRAY_STRUCT: &[u8] = include_bytes!("pose_array_struct.bfbs");
pub const POSE_STAMPED: &[u8] = include_bytes!("pose_stamped.bfbs");
pub const POSE_STAMPED_FLAT: &[u8] = include_bytes!("pose_stamped_flat.bfbs");
pub const POSE_WITH_COVARIANCE: &[u8] = include_bytes!("pose_with_covariance.bfbs");
pub const POSE_WITH_COVARIANCE_STAMPED: &[u8] = include_bytes!("pose_with_covariance_stamped.bfbs");
pub const TIME: &[u8] = include_bytes!("time.bfbs");
pub const TIME_LOSSY: &[u8] = include_bytes!("time_lossy.bfbs");
pub const TIME_MISMATCHED: &[u8] = include_bytes!("time_mismatched.bfbs");
pub const TIME_NESTED: &[u8] = include_bytes!("time_nested.bfbs");
pub const TIME_NESTED_STRUCT: &[u8] = include_bytes!("time_nested_struct.bfbs");
pub const TIME_RENAMED: &[u8] = include_bytes!("time_renamed.bfbs");
pub const TIME_RENAMED_TABLE: &[u8] = include_bytes!("time_renamed_table.bfbs");
pub const UINT8_ENUM: &[u8] = include_bytes!("uint8_enum.bfbs");
pub const WSTRING: &[u8] = include_bytes!("wstring.bfbs");

#[path = "arrays_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod arrays;

#[path = "channel_float32_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod channel_float32;

#[path = "header_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod header;

#[path = "header_struct_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod header_struct;

#[path = "joint_state_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod joint_state;

#[path = "multi_array_dimension_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod multi_array_dimension;

#[path = "point_cloud_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod point_cloud;

#[path = "pose_array_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_array;

#[path = "pose_array_struct_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_array_struct;

#[path = "pose_stamped_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_stamped;

#[path = "pose_with_covariance_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_with_covariance;

#[path = "pose_with_covariance_stamped_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_with_covariance_stamped;

#[path = "time_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod time;

#[path = "uint8_enum_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod uint8_enum;

#[path = "time_renamed_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod time_renamed;

#[path = "joint_state_flat_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod joint_state_flat;

#[path = "pose_stamped_flat_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_stamped_flat;

#[path = "channel_float32_mismatched_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod channel_float32_mismatched;

#[path = "time_lossy_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod time_lossy;

#[path = "time_nested_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod time_nested;

#[path = "time_nested_struct_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod time_nested_struct;

pub mod foxglove;
