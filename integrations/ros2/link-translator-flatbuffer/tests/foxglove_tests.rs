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

use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_integrations_ros2_link_translator_flatbuffer::Compiled;

use crate::schemas;
use crate::schemas::foxglove::camera_calibration::foxglove as camera_calibration;
use crate::schemas::foxglove::compressed_image::foxglove as compressed_image;
use crate::schemas::foxglove::frame_transform::foxglove as frame_transform;
use crate::schemas::foxglove::frame_transforms::foxglove as frame_transforms;
use crate::schemas::foxglove::location_fix::foxglove as location_fix;
use crate::schemas::foxglove::log::foxglove as log;
use crate::schemas::foxglove::odometry::foxglove as odometry;
use crate::schemas::foxglove::point3_in_frame::foxglove as point3_in_frame;
use crate::schemas::foxglove::pose_in_frame::foxglove as pose_in_frame;
use crate::schemas::foxglove::poses_in_frame::foxglove as poses_in_frame;
use crate::schemas::foxglove::raw_image::foxglove as raw_image;
use crate::testing::messages::{
    self, camera_info_message, compressed_image_message, image_message, log_message,
    nav_sat_fix_message, odometry_message, point_stamped_message, pose_array_message,
    pose_stamped_message, tf_message, transform_stamped_message,
};
use crate::testing::overlays::{self, foxglove};
use crate::testing::{compile_with, decode, encode, serialize};

fn compile(overlays: &[&str], schema: &[u8], message: &str) -> Compiled {
    let overlays = overlays::parse(&overlays.concat());
    compile_with(&overlays, schema, message).expect("compiles")
}

#[test]
fn a_camera_info_translates_to_a_camera_calibration_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::CAMERA_CALIBRATION],
        schemas::foxglove::CAMERA_CALIBRATION,
        messages::CAMERA_INFO,
    );
    let message = camera_info_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded =
        camera_calibration::root_as_camera_calibration(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    assert_that!(decoded.width(), eq message.width);
    assert_that!(decoded.height(), eq message.height);
    let k: Vec<f64> = decoded.k().expect("has k").iter().collect();
    assert_that!(k, eq message.k.to_vec());
    let p: Vec<f64> = decoded.p().expect("has p").iter().collect();
    assert_that!(p, eq message.p.to_vec());
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_compressed_image_translates_to_a_compressed_image_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::COMPRESSED_IMAGE],
        schemas::foxglove::COMPRESSED_IMAGE,
        messages::COMPRESSED_IMAGE,
    );
    let message = compressed_image_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = compressed_image::root_as_compressed_image(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    let format = message.format.to_string();
    assert_that!(decoded.format(), eq Some(format.as_str()));
    let data = decoded.data().expect("has data").bytes().to_vec();
    assert_that!(data, eq message.data.to_vec());
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_transform_stamped_translates_to_a_frame_transform_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::FRAME_TRANSFORM],
        schemas::foxglove::FRAME_TRANSFORM,
        messages::TRANSFORM_STAMPED,
    );
    let message = transform_stamped_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = frame_transform::root_as_frame_transform(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let parent_frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.parent_frame_id(), eq Some(parent_frame_id.as_str()));
    let child_frame_id = message.child_frame_id.to_string();
    assert_that!(decoded.child_frame_id(), eq Some(child_frame_id.as_str()));
    let translation = decoded.translation().expect("has a translation");
    assert_that!(translation.x(), eq message.transform.translation.x);
    assert_that!(translation.z(), eq message.transform.translation.z);
    let rotation = decoded.rotation().expect("has a rotation");
    assert_that!(rotation.w(), eq message.transform.rotation.w);
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_tf_message_translates_to_frame_transforms_and_back() {
    let compiled = compile(
        &[
            foxglove::TIME,
            foxglove::FRAME_TRANSFORM,
            foxglove::FRAME_TRANSFORMS,
        ],
        schemas::foxglove::FRAME_TRANSFORMS,
        messages::TF_MESSAGE,
    );
    let message = tf_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = frame_transforms::root_as_frame_transforms(&flatbuffer).expect("is a flatbuffer");
    let transforms = decoded.transforms().expect("has transforms");
    assert_that!(transforms.len(), eq message.transforms.len());
    for (transform, expected) in transforms.iter().zip(message.transforms.iter()) {
        let parent_frame_id = expected.header.frame_id.to_string();
        assert_that!(transform.parent_frame_id(), eq Some(parent_frame_id.as_str()));
        let child_frame_id = expected.child_frame_id.to_string();
        assert_that!(transform.child_frame_id(), eq Some(child_frame_id.as_str()));
        let translation = transform.translation().expect("has a translation");
        assert_that!(translation.x(), eq expected.transform.translation.x);
    }
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_nav_sat_fix_translates_to_a_location_fix_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::LOCATION_FIX],
        schemas::foxglove::LOCATION_FIX,
        messages::NAV_SAT_FIX,
    );
    let message = nav_sat_fix_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = location_fix::root_as_location_fix(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    assert_that!(decoded.latitude(), eq message.latitude);
    assert_that!(decoded.longitude(), eq message.longitude);
    assert_that!(decoded.altitude(), eq message.altitude);
    let position_covariance: Vec<f64> = decoded
        .position_covariance()
        .expect("has a position covariance")
        .iter()
        .collect();
    assert_that!(position_covariance, eq message.position_covariance.to_vec());
    assert_that!(
        decoded.position_covariance_type(),
        eq location_fix::PositionCovarianceType::DIAGONAL_KNOWN
    );
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_log_translates_to_a_log_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::LOG],
        schemas::foxglove::LOG,
        messages::LOG,
    );
    let message = log_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = log::root_as_log(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.stamp.nanosec);
    assert_that!(decoded.level(), eq log::LogLevel::INFO);
    let text = message.msg.to_string();
    assert_that!(decoded.message(), eq Some(text.as_str()));
    let name = message.name.to_string();
    assert_that!(decoded.name(), eq Some(name.as_str()));
    let file = message.file.to_string();
    assert_that!(decoded.file(), eq Some(file.as_str()));
    assert_that!(decoded.line(), eq message.line);
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn an_odometry_translates_to_an_odometry_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::ODOMETRY],
        schemas::foxglove::ODOMETRY,
        messages::ODOMETRY,
    );
    let message = odometry_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = odometry::root_as_odometry(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    let body_frame_id = message.child_frame_id.to_string();
    assert_that!(decoded.body_frame_id(), eq Some(body_frame_id.as_str()));
    let position = decoded
        .pose()
        .expect("has a pose")
        .position()
        .expect("has a position");
    assert_that!(position.x(), eq message.pose.pose.position.x);
    let linear_velocity = decoded.linear_velocity().expect("has a linear velocity");
    assert_that!(linear_velocity.x(), eq message.twist.twist.linear.x);
    let angular_velocity = decoded.angular_velocity().expect("has an angular velocity");
    assert_that!(angular_velocity.z(), eq message.twist.twist.angular.z);
    let pose_covariance: Vec<f64> = decoded
        .pose_covariance()
        .expect("has a pose covariance")
        .iter()
        .collect();
    assert_that!(pose_covariance, eq message.pose.covariance.to_vec());
    let velocity_covariance: Vec<f64> = decoded
        .velocity_covariance()
        .expect("has a velocity covariance")
        .iter()
        .collect();
    assert_that!(velocity_covariance, eq message.twist.covariance.to_vec());
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_point_stamped_translates_to_a_point3_in_frame_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::POINT3_IN_FRAME],
        schemas::foxglove::POINT3_IN_FRAME,
        messages::POINT_STAMPED,
    );
    let message = point_stamped_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = point3_in_frame::root_as_point_3_in_frame(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    let point = decoded.point().expect("has a point");
    assert_that!(point.x(), eq message.point.x);
    assert_that!(point.y(), eq message.point.y);
    assert_that!(point.z(), eq message.point.z);
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_pose_stamped_translates_to_a_pose_in_frame_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::POSE_IN_FRAME],
        schemas::foxglove::POSE_IN_FRAME,
        messages::POSE_STAMPED,
    );
    let message = pose_stamped_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = pose_in_frame::root_as_pose_in_frame(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    let pose = decoded.pose().expect("has a pose");
    let position = pose.position().expect("has a position");
    assert_that!(position.x(), eq message.pose.position.x);
    let orientation = pose.orientation().expect("has an orientation");
    assert_that!(orientation.w(), eq message.pose.orientation.w);
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn a_pose_array_translates_to_poses_in_frame_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::POSES_IN_FRAME],
        schemas::foxglove::POSES_IN_FRAME,
        messages::POSE_ARRAY,
    );
    let message = pose_array_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = poses_in_frame::root_as_poses_in_frame(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    let poses = decoded.poses().expect("has poses");
    assert_that!(poses.len(), eq message.poses.len());
    for (pose, expected) in poses.iter().zip(message.poses.iter()) {
        let position = pose.position().expect("has a position");
        assert_that!(position.x(), eq expected.position.x);
        let orientation = pose.orientation().expect("has an orientation");
        assert_that!(orientation.w(), eq expected.orientation.w);
    }
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}

#[test]
fn an_image_translates_to_a_raw_image_and_back() {
    let compiled = compile(
        &[foxglove::TIME, foxglove::RAW_IMAGE],
        schemas::foxglove::RAW_IMAGE,
        messages::IMAGE,
    );
    let message = image_message();
    let cdr = serialize(&message);

    let flatbuffer = decode(&compiled, &cdr);

    let decoded = raw_image::root_as_raw_image(&flatbuffer).expect("is a flatbuffer");
    let timestamp = decoded.timestamp().expect("has a timestamp");
    assert_that!(timestamp.sec(), eq message.header.stamp.sec as u32);
    assert_that!(timestamp.nsec(), eq message.header.stamp.nanosec);
    let frame_id = message.header.frame_id.to_string();
    assert_that!(decoded.frame_id(), eq Some(frame_id.as_str()));
    assert_that!(decoded.width(), eq message.width);
    assert_that!(decoded.height(), eq message.height);
    let encoding = message.encoding.to_string();
    assert_that!(decoded.encoding(), eq Some(encoding.as_str()));
    assert_that!(decoded.step(), eq message.step);
    let data = decoded.data().expect("has data").bytes().to_vec();
    assert_that!(data, eq message.data.to_vec());
    assert_that!(encode(&compiled, &flatbuffer), eq cdr);
}
