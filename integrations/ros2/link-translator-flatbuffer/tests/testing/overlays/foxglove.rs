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

pub const TIME: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "foxglove.Time"
pairs = [
    { ros2 = "sec", flatbuffer = "sec", lossy = true },
    { ros2 = "nanosec", flatbuffer = "nsec" },
]
"#;

pub const CAMERA_CALIBRATION: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/CameraInfo"
flatbuffer = "foxglove.CameraCalibration"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
constants = [
    { ros2 = "binning_x", value = 0 },
    { ros2 = "binning_y", value = 0 },
    { ros2 = "roi.x_offset", value = 0 },
    { ros2 = "roi.y_offset", value = 0 },
    { ros2 = "roi.height", value = 0 },
    { ros2 = "roi.width", value = 0 },
    { ros2 = "roi.do_rectify", value = false },
]
"#;

pub const COMPRESSED_IMAGE: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/CompressedImage"
flatbuffer = "foxglove.CompressedImage"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
"#;

pub const FRAME_TRANSFORM: &str = r#"
[[overlay]]
ros2 = "geometry_msgs/msg/TransformStamped"
flatbuffer = "foxglove.FrameTransform"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "parent_frame_id" },
    { ros2 = "transform.translation", flatbuffer = "translation" },
    { ros2 = "transform.rotation", flatbuffer = "rotation" },
]
"#;

pub const FRAME_TRANSFORMS: &str = r#"
[[overlay]]
ros2 = "tf2_msgs/msg/TFMessage"
flatbuffer = "foxglove.FrameTransforms"
"#;

pub const LOCATION_FIX: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/NavSatFix"
flatbuffer = "foxglove.LocationFix"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
constants = [
    { ros2 = "status.status", value = 0 },
    { ros2 = "status.service", value = 1 },
]
"#;

pub const LOG: &str = r#"
[[overlay]]
ros2 = "rcl_interfaces/msg/Log"
flatbuffer = "foxglove.Log"
pairs = [
    { ros2 = "stamp", flatbuffer = "timestamp" },
    { ros2 = "level", flatbuffer = "level", factor = 10 },
    { ros2 = "msg", flatbuffer = "message" },
]
constants = [
    { ros2 = "function", value = "" },
]
"#;

pub const ODOMETRY: &str = r#"
[[overlay]]
ros2 = "nav_msgs/msg/Odometry"
flatbuffer = "foxglove.Odometry"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
    { ros2 = "child_frame_id", flatbuffer = "body_frame_id" },
    { ros2 = "pose.pose", flatbuffer = "pose" },
    { ros2 = "pose.covariance", flatbuffer = "pose_covariance" },
    { ros2 = "twist.twist.linear", flatbuffer = "linear_velocity" },
    { ros2 = "twist.twist.angular", flatbuffer = "angular_velocity" },
    { ros2 = "twist.covariance", flatbuffer = "velocity_covariance" },
]
"#;

pub const POINT3_IN_FRAME: &str = r#"
[[overlay]]
ros2 = "geometry_msgs/msg/PointStamped"
flatbuffer = "foxglove.Point3InFrame"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
"#;

pub const POSE_IN_FRAME: &str = r#"
[[overlay]]
ros2 = "geometry_msgs/msg/PoseStamped"
flatbuffer = "foxglove.PoseInFrame"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
"#;

pub const POSES_IN_FRAME: &str = r#"
[[overlay]]
ros2 = "geometry_msgs/msg/PoseArray"
flatbuffer = "foxglove.PosesInFrame"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
"#;

pub const RAW_IMAGE: &str = r#"
[[overlay]]
ros2 = "sensor_msgs/msg/Image"
flatbuffer = "foxglove.RawImage"
pairs = [
    { ros2 = "header.stamp", flatbuffer = "timestamp" },
    { ros2 = "header.frame_id", flatbuffer = "frame_id" },
]
constants = [
    { ros2 = "is_bigendian", value = 0 },
]
"#;
