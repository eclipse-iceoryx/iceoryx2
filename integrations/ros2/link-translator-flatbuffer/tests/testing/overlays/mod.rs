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

pub mod foxglove;

use iceoryx2_integrations_ros2_link_translator_flatbuffer::Overlays;

/// The overlays of the config `toml`.
pub fn parse(toml: &str) -> Overlays {
    let config = toml::from_str(toml).expect("is an overlay config");
    Overlays::new(config).expect("are overlays")
}

/// Pairs the `nanosec` of a time with the field `nsec`.
pub const TIME_RENAMED: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
pairs = [{ ros2 = "nanosec", flatbuffer = "nsec" }]
"#;

/// Pairs the members of the header of a joint state with fields of its table.
pub const JOINT_STATE_FLAT: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/JointState"
flatbuffer = "sensor_msgs.msg.JointState"
pairs = [
    { ros2 = "header.stamp.sec", flatbuffer = "sec" },
    { ros2 = "header.stamp.nanosec", flatbuffer = "nanosec" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
"#;

/// Pairs the scalars of the position and the orientation of a pose with
/// fields of its struct.
pub const POSE_FLAT: &str = r#"
[[overlay]]
ros2 = "geometry_msgs/msg/Pose"
flatbuffer = "geometry_msgs.msg.Pose"
pairs = [
    { ros2 = "position.x", flatbuffer = "x" },
    { ros2 = "position.y", flatbuffer = "y" },
    { ros2 = "position.z", flatbuffer = "z" },
    { ros2 = "orientation.x", flatbuffer = "qx" },
    { ros2 = "orientation.y", flatbuffer = "qy" },
    { ros2 = "orientation.z", flatbuffer = "qz" },
    { ros2 = "orientation.w", flatbuffer = "qw" },
]
"#;

/// Pairs the signed `sec` of a time with an unsigned field.
pub const TIME_LOSSY: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
pairs = [{ ros2 = "sec", flatbuffer = "sec", lossy = true }]
"#;

/// Pairs the `float32` values of a channel with a vector of `float64`.
pub const CHANNEL_FLOAT32_LOSSY: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/ChannelFloat32"
flatbuffer = "sensor_msgs.msg.ChannelFloat32"
pairs = [{ ros2 = "values", flatbuffer = "values", lossy = true }]
"#;

/// Scales the `nanosec` of a time by 1000.
pub const TIME_SCALED: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
pairs = [{ ros2 = "nanosec", flatbuffer = "nanosec", factor = 1000 }]
"#;

/// Scales the `float32` values of a channel by 10.
pub const CHANNEL_FLOAT32_SCALED: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/ChannelFloat32"
flatbuffer = "sensor_msgs.msg.ChannelFloat32"
pairs = [{ ros2 = "values", flatbuffer = "values", factor = 10 }]
"#;

/// Fills the `nanosec` of a time with 5.
pub const TIME_CONSTANT_MEMBER: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
constants = [{ ros2 = "nanosec", value = 5 }]
"#;

/// Fills the `nanosec` of a time with 5 and the field `nanosec` with 7.
pub const TIME_CONSTANTS: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
constants = [
    { ros2 = "nanosec", value = 5 },
    { flatbuffer = "nanosec", value = 7 },
]
"#;

/// Fills the `frame_id` of a header with `map` and the field `frame_id` with
/// `odom`.
pub const HEADER_CONSTANTS: &str = r#"
[[overlay]]
ros2 = "std_msgs/msg/Header"
flatbuffer = "std_msgs.msg.Header"
constants = [
    { ros2 = "frame_id", value = "map" },
    { flatbuffer = "frame_id", value = "odom" },
]
"#;

/// Fills the `nanosec` of a time with a string.
pub const TIME_CONSTANT_OF_ANOTHER_KIND: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
constants = [{ ros2 = "nanosec", value = "soon" }]
"#;

/// Fills the unsigned `nanosec` of a time with a negative value.
pub const TIME_CONSTANT_OUT_OF_RANGE: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
constants = [{ ros2 = "nanosec", value = -1 }]
"#;

/// Pairs a time with the table `other.Time` and its `nanosec` with the
/// field `nsec`.
pub const TIME_RENAMED_TABLE: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "other.Time"
pairs = [{ ros2 = "nanosec", flatbuffer = "nsec" }]
"#;

/// Pairs a stamped pose with the table `foxglove.PoseInFrame`.
pub const POSE_STAMPED_AS_POSE_IN_FRAME: &str = r#"
[[overlay]]
ros2 = "geometry_msgs/msg/PoseStamped"
flatbuffer = "foxglove.PoseInFrame"
"#;

/// Pairs the members of a time with the fields of the table or struct in the
/// field `parts`.
pub const TIME_NESTED: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
pairs = [
    { ros2 = "sec", flatbuffer = "parts.sec" },
    { ros2 = "nanosec", flatbuffer = "parts.nanosec" },
]
"#;

/// Pairs the `sec` of a time with a path through a scalar.
pub const TIME_PATH_THROUGH_A_SCALAR: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
pairs = [{ ros2 = "sec", flatbuffer = "nanosec.sec" }]
"#;
