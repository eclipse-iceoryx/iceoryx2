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

use serde::{Deserialize, Serialize};

/// The overlays of a schema family.
///
/// Loadable from any format serde supports. In TOML, with every rule:
///
/// ```toml
/// [[overlay]]
/// ros2 = "builtin_interfaces/msg/Time"
/// flatbuffer = "foxglove.Time"
/// pairs = [
///     { ros2 = "sec", flatbuffer = "sec", lossy = true },
///     { ros2 = "nanosec", flatbuffer = "nsec" },
/// ]
///
/// [[overlay]]
/// ros2 = "geometry_msgs/msg/PoseStamped"
/// flatbuffer = "foxglove.PoseInFrame"
/// pairs = [
///     { ros2 = "header.stamp", flatbuffer = "timestamp" },
///     { ros2 = "header.frame_id", flatbuffer = "frame_id" },
/// ]
///
/// [[overlay]]
/// ros2 = "rcl_interfaces/msg/Log"
/// flatbuffer = "foxglove.Log"
/// pairs = [
///     { ros2 = "level", flatbuffer = "level", factor = 10 },
/// ]
/// constants = [
///     { ros2 = "function", value = "" },
/// ]
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, rename = "overlay")]
    pub overlays: Vec<Overlay>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Overlay {
    /// The ROS 2 message type e.g. `std_msgs/msg/Header`.
    pub ros2: String,
    /// The flatbuffer table e.g. `foxglove.Time`.
    pub flatbuffer: String,
    #[serde(default)]
    pub pairs: Vec<Pair>,
    #[serde(default)]
    pub constants: Vec<Constant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    /// The member's path from the message e.g. `header.frame_id`.
    pub ros2: String,
    /// The field's path from the table e.g. `parent_frame_id`.
    pub flatbuffer: String,
    /// Whether lossy conversions between equivalent types is allowed.
    #[serde(default)]
    pub lossy: bool,
    /// Optionally multiply values of the pair by this factor.
    #[serde(default)]
    pub factor: Option<u32>,
}

/// Fills in a member or field that is absent from the other type
/// description.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Constant {
    /// The member's path from the message e.g. `header.frame_id`.
    #[serde(default)]
    pub ros2: Option<String>,
    /// The field's path from the table e.g. `parent_frame_id`.
    #[serde(default)]
    pub flatbuffer: Option<String>,
    pub value: Value,
}

/// The value of a constant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
}
