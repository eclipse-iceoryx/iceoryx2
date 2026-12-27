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

use flatbuffers::FlatBufferBuilder;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_integrations_ros2_link_adapter::cdr::writer;
use iceoryx2_integrations_ros2_link_translator_flatbuffer::{
    self as translator, FormatError, cdr, flatbuffer,
};
use iceoryx2_link_backend::wire::region::Region;
use ros_env::builtin_interfaces::msg::rmw::Time;
use ros_env::geometry_msgs::msg::rmw::{
    Point, Pose, PoseArray, PoseWithCovariance, PoseWithCovarianceStamped, Quaternion,
};
use ros_env::sensor_msgs::msg::rmw::{ChannelFloat32, JointState};
use ros_env::std_msgs::msg::rmw::{Header, MultiArrayDimension, UInt8};

use crate::schemas;
use crate::schemas::arrays::test_msgs::msg as arrays;
use crate::schemas::channel_float32_mismatched::sensor_msgs::msg as channel_float32_mismatched;
use crate::schemas::time_lossy::builtin_interfaces::msg as time_lossy;
use crate::schemas::time_nested::builtin_interfaces::msg as time_nested;
use crate::schemas::time_nested_struct::builtin_interfaces::msg as time_nested_struct;
use crate::schemas::time_renamed::builtin_interfaces::msg as time_renamed;
use crate::schemas::uint8_enum::std_msgs::msg as uint8_enum;
use crate::testing::compile_with;
use crate::testing::flatbuffers::{
    ToFlatbuffer, empty_flatbuffer, header_flatbuffer_with_a_struct_stamp,
    header_flatbuffer_without_a_stamp, joint_state_flatbuffer_with_a_flat_header,
    pose_array_flatbuffer_with_struct_poses, pose_stamped_flatbuffer_with_a_flat_pose,
    pose_with_covariance_flatbuffer,
};
use crate::testing::messages;
use crate::testing::messages::{
    arrays_message_of_zeros, joint_state_message, point_cloud_message, pose_array_message,
    pose_stamped_message, pose_with_covariance_message, pose_with_covariance_stamped_message,
};
use crate::testing::overlays;
use crate::testing::{compile, encode, serialize};

#[test]
fn matches_the_rmw_for_scalars() {
    let compiled = compile(schemas::TIME, messages::TIME).expect("compiles");
    let message = Time {
        sec: 1_700_000_000,
        nanosec: 123_456_789,
    };

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    // The rmw reports its size estimate as the length and zero-fills past
    // the message.
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_fields_declared_in_another_order() {
    let compiled = compile(
        schemas::MULTI_ARRAY_DIMENSION,
        messages::MULTI_ARRAY_DIMENSION,
    )
    .expect("compiles");
    let message = MultiArrayDimension {
        label: "rows".into(),
        size: 2,
        stride: 6,
    };

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_absent_fields_as_their_defaults() {
    const STRIDE_DEFAULT: u32 = 1;

    let compiled = compile(
        schemas::MULTI_ARRAY_DIMENSION,
        messages::MULTI_ARRAY_DIMENSION,
    )
    .expect("compiles");
    let message = MultiArrayDimension {
        label: "".into(),
        size: 0,
        stride: STRIDE_DEFAULT,
    };

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn refuses_a_flatbuffer_without_a_root_offset() {
    const NO_ROOT_OFFSET: [u8; 2] = [0; 2];

    let compiled = compile(schemas::TIME, messages::TIME).expect("compiles");
    let mut cdr: Vec<u8> = Vec::new();

    let mut writer = writer::Writer::new(cdr.forward()).expect("starts the CDR");

    let error = translator::flatbuffer_to_cdr(&compiled, &NO_ROOT_OFFSET, &mut writer)
        .expect_err("refuses");

    assert_that!(error, eq FormatError::Read(flatbuffer::ReadError::MissingRootOffset));
}

#[test]
fn matches_the_rmw_for_a_nested_table() {
    let compiled = compile(schemas::HEADER, messages::HEADER).expect("compiles");
    let message = Header {
        stamp: Time {
            sec: 1_700_000_000,
            nanosec: 123_456_789,
        },
        frame_id: "base_link".into(),
    };

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_absent_nested_table_as_its_defaults() {
    let compiled = compile(schemas::HEADER, messages::HEADER).expect("compiles");
    let message = Header {
        stamp: Time { sec: 0, nanosec: 0 },
        frame_id: "base_link".into(),
    };

    let mut encoded_bytes = encode(&compiled, &header_flatbuffer_without_a_stamp(&message));

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_struct() {
    let compiled = compile(schemas::HEADER_STRUCT, messages::HEADER).expect("compiles");
    let message = Header {
        stamp: Time {
            sec: 1_700_000_000,
            nanosec: 123_456_789,
        },
        frame_id: "base_link".into(),
    };

    let mut encoded_bytes = encode(&compiled, &header_flatbuffer_with_a_struct_stamp(&message));

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_absent_struct_as_zeros() {
    let compiled = compile(schemas::HEADER_STRUCT, messages::HEADER).expect("compiles");
    let message = Header {
        stamp: Time { sec: 0, nanosec: 0 },
        frame_id: "base_link".into(),
    };

    let mut encoded_bytes = encode(&compiled, &header_flatbuffer_without_a_stamp(&message));

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_struct_inside_a_struct() {
    let compiled = compile(schemas::POSE_STAMPED, messages::POSE_STAMPED).expect("compiles");
    let message = pose_stamped_message();

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_scalar_sequence() {
    let compiled = compile(schemas::CHANNEL_FLOAT32, messages::CHANNEL_FLOAT32).expect("compiles");
    let message = ChannelFloat32 {
        name: "intensity".into(),
        values: vec![0.5, -1.25, 3.0].into(),
    };

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_absent_vector_as_an_empty_sequence() {
    let compiled = compile(schemas::CHANNEL_FLOAT32, messages::CHANNEL_FLOAT32).expect("compiles");
    let message = ChannelFloat32 {
        name: "".into(),
        values: vec![].into(),
    };

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_scalar_array() {
    let compiled = compile(
        schemas::POSE_WITH_COVARIANCE,
        messages::POSE_WITH_COVARIANCE,
    )
    .expect("compiles");
    let message = pose_with_covariance_message();

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_absent_vector_as_an_array_of_zeros() {
    const COVARIANCE_NUMBER_OF_ELEMENTS: usize = 36;

    let compiled = compile(
        schemas::POSE_WITH_COVARIANCE,
        messages::POSE_WITH_COVARIANCE,
    )
    .expect("compiles");
    let message = PoseWithCovariance {
        pose: Pose {
            position: Point {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            orientation: Quaternion {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
        },
        covariance: [0.0; COVARIANCE_NUMBER_OF_ELEMENTS],
    };

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn refuses_a_vector_with_another_number_of_elements() {
    const COVARIANCE_NUMBER_OF_ELEMENTS: usize = 36;
    const TOO_FEW_ELEMENTS: [f64; 3] = [1.0, 2.0, 3.0];

    let compiled = compile(
        schemas::POSE_WITH_COVARIANCE,
        messages::POSE_WITH_COVARIANCE,
    )
    .expect("compiles");
    let flatbuffer =
        pose_with_covariance_flatbuffer(&pose_with_covariance_message().pose, &TOO_FEW_ELEMENTS);
    let mut cdr: Vec<u8> = Vec::new();

    let mut writer = writer::Writer::new(cdr.forward()).expect("starts the CDR");

    let error =
        translator::flatbuffer_to_cdr(&compiled, &flatbuffer, &mut writer).expect_err("refuses");

    assert_that!(
        error,
        eq FormatError::Write(cdr::WriteError::ArrayLength {
            expected: COVARIANCE_NUMBER_OF_ELEMENTS,
            actual: TOO_FEW_ELEMENTS.len(),
        })
    );
}

#[test]
fn matches_the_rmw_for_an_array_inside_a_struct() {
    let compiled = compile(
        schemas::POSE_WITH_COVARIANCE_STAMPED,
        messages::POSE_WITH_COVARIANCE_STAMPED,
    )
    .expect("compiles");
    let message = pose_with_covariance_stamped_message();

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_string_sequence() {
    let compiled = compile(schemas::JOINT_STATE, messages::JOINT_STATE).expect("compiles");
    let message = joint_state_message();

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_absent_string_vector_as_an_empty_sequence() {
    let compiled = compile(schemas::JOINT_STATE, messages::JOINT_STATE).expect("compiles");
    let message = JointState {
        header: Header {
            stamp: Time { sec: 0, nanosec: 0 },
            frame_id: "".into(),
        },
        name: vec![].into(),
        position: vec![].into(),
        velocity: vec![].into(),
        effort: vec![].into(),
    };

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_message_sequence() {
    let compiled = compile(schemas::POSE_ARRAY, messages::POSE_ARRAY).expect("compiles");
    let message = pose_array_message();

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_absent_table_vector_as_an_empty_sequence() {
    let compiled = compile(schemas::POSE_ARRAY, messages::POSE_ARRAY).expect("compiles");
    let message = PoseArray {
        header: Header {
            stamp: Time { sec: 0, nanosec: 0 },
            frame_id: "".into(),
        },
        poses: vec![].into(),
    };

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_message_elements_of_varying_size() {
    let compiled = compile(schemas::POINT_CLOUD, messages::POINT_CLOUD).expect("compiles");
    let message = point_cloud_message();

    let mut encoded_bytes = encode(&compiled, &message.to_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_a_vector_of_structs() {
    let compiled = compile(schemas::POSE_ARRAY_STRUCT, messages::POSE_ARRAY).expect("compiles");
    let message = pose_array_message();

    let mut encoded_bytes = encode(
        &compiled,
        &pose_array_flatbuffer_with_struct_poses(&message),
    );

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_array_inside_an_absent_struct_as_zeros() {
    const COVARIANCE_NUMBER_OF_ELEMENTS: usize = 36;

    let compiled = compile(
        schemas::POSE_WITH_COVARIANCE_STAMPED,
        messages::POSE_WITH_COVARIANCE_STAMPED,
    )
    .expect("compiles");
    let message = PoseWithCovarianceStamped {
        header: Header {
            stamp: Time { sec: 0, nanosec: 0 },
            frame_id: "".into(),
        },
        pose: PoseWithCovariance {
            pose: Pose {
                position: Point {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                orientation: Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 0.0,
                },
            },
            covariance: [0.0; COVARIANCE_NUMBER_OF_ELEMENTS],
        },
    };

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_an_enum_as_its_integer() {
    let compiled = compile(schemas::UINT8_ENUM, messages::UINT8).expect("compiles");
    let message = UInt8 {
        data: uint8_enum::Level::High.0,
    };
    let mut builder = FlatBufferBuilder::new();
    let root = uint8_enum::UInt8::create(
        &mut builder,
        &uint8_enum::UInt8Args {
            data: uint8_enum::Level::High,
        },
    );
    builder.finish_minimal(root);

    let mut encoded_bytes = encode(&compiled, builder.finished_data());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_absent_vectors_as_string_and_message_arrays_of_zeros() {
    let compiled = compile(schemas::ARRAYS, messages::ARRAYS).expect("compiles");

    let mut encoded_bytes = encode(&compiled, &empty_flatbuffer());

    let rmw_bytes = serialize(&arrays_message_of_zeros());
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn refuses_a_vector_of_tables_with_another_number_of_elements() {
    const NUMBER_OF_ELEMENTS: usize = 3;
    const TOO_FEW_ELEMENTS: usize = 2;

    let compiled = compile(schemas::ARRAYS, messages::ARRAYS).expect("compiles");
    let mut builder = FlatBufferBuilder::new();
    let basic_types: Vec<_> = (0..TOO_FEW_ELEMENTS)
        .map(|_| arrays::BasicTypes::create(&mut builder, &arrays::BasicTypesArgs::default()))
        .collect();
    let basic_types = builder.create_vector(&basic_types);
    let root = arrays::Arrays::create(
        &mut builder,
        &arrays::ArraysArgs {
            basic_types_values: Some(basic_types),
            ..Default::default()
        },
    );
    builder.finish_minimal(root);
    let mut cdr: Vec<u8> = Vec::new();

    let mut writer = writer::Writer::new(cdr.forward()).expect("starts the CDR");

    let error = translator::flatbuffer_to_cdr(&compiled, builder.finished_data(), &mut writer)
        .expect_err("refuses");

    assert_that!(
        error,
        eq FormatError::Write(cdr::WriteError::ArrayLength { expected: NUMBER_OF_ELEMENTS, actual: TOO_FEW_ELEMENTS })
    );
}

#[test]
fn matches_the_rmw_for_a_field_an_overlay_names() {
    let overlays = overlays::parse(overlays::TIME_RENAMED);
    let compiled =
        compile_with(&overlays, schemas::TIME_RENAMED, messages::TIME).expect("compiles");
    let message = Time {
        sec: 1_700_000_000,
        nanosec: 123_456_789,
    };
    let mut builder = FlatBufferBuilder::new();
    let root = time_renamed::Time::create(
        &mut builder,
        &time_renamed::TimeArgs {
            sec: message.sec,
            nsec: message.nanosec,
        },
    );
    builder.finish_minimal(root);

    let mut encoded_bytes = encode(&compiled, builder.finished_data());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_members_below_a_path() {
    let overlays = overlays::parse(overlays::JOINT_STATE_FLAT);
    let compiled = compile_with(&overlays, schemas::JOINT_STATE_FLAT, messages::JOINT_STATE)
        .expect("compiles");
    let message = joint_state_message();

    let mut encoded_bytes = encode(
        &compiled,
        &joint_state_flatbuffer_with_a_flat_header(&message),
    );

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn matches_the_rmw_for_members_below_a_path_in_a_struct() {
    let overlays = overlays::parse(overlays::POSE_FLAT);
    let compiled = compile_with(
        &overlays,
        schemas::POSE_STAMPED_FLAT,
        messages::POSE_STAMPED,
    )
    .expect("compiles");
    let message = pose_stamped_message();

    let mut encoded_bytes = encode(
        &compiled,
        &pose_stamped_flatbuffer_with_a_flat_pose(&message),
    );

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn converts_the_value_of_a_lossy_pair() {
    let overlays = overlays::parse(overlays::TIME_LOSSY);
    let compiled = compile_with(&overlays, schemas::TIME_LOSSY, messages::TIME).expect("compiles");
    let message = Time {
        sec: 1_700_000_000,
        nanosec: 123_456_789,
    };
    let mut builder = FlatBufferBuilder::new();
    let root = time_lossy::Time::create(
        &mut builder,
        &time_lossy::TimeArgs {
            sec: message.sec as u32,
            nanosec: message.nanosec,
        },
    );
    builder.finish_minimal(root);

    let mut encoded_bytes = encode(&compiled, builder.finished_data());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn refuses_a_value_outside_the_range_of_its_member() {
    const BEYOND_INT32: u32 = 3_000_000_000;

    let overlays = overlays::parse(overlays::TIME_LOSSY);
    let compiled = compile_with(&overlays, schemas::TIME_LOSSY, messages::TIME).expect("compiles");
    let mut builder = FlatBufferBuilder::new();
    let root = time_lossy::Time::create(
        &mut builder,
        &time_lossy::TimeArgs {
            sec: BEYOND_INT32,
            nanosec: 0,
        },
    );
    builder.finish_minimal(root);
    let mut cdr: Vec<u8> = Vec::new();

    let mut writer = writer::Writer::new(cdr.forward()).expect("starts the CDR");

    let error = translator::flatbuffer_to_cdr(&compiled, builder.finished_data(), &mut writer)
        .expect_err("refuses");

    assert_that!(error, eq FormatError::Write(cdr::WriteError::OutOfRange));
}

#[test]
fn converts_the_elements_of_a_lossy_sequence() {
    const VALUES: [f32; 3] = [0.5, -1.25, 3.0];

    let overlays = overlays::parse(overlays::CHANNEL_FLOAT32_LOSSY);
    let compiled = compile_with(
        &overlays,
        schemas::CHANNEL_FLOAT32_MISMATCHED,
        messages::CHANNEL_FLOAT32,
    )
    .expect("compiles");
    let message = ChannelFloat32 {
        name: "intensity".into(),
        values: VALUES.to_vec().into(),
    };
    let mut builder = FlatBufferBuilder::new();
    let name = builder.create_string("intensity");
    let values: Vec<f64> = VALUES.iter().map(|value| f64::from(*value)).collect();
    let values = builder.create_vector(&values);
    let root = channel_float32_mismatched::ChannelFloat32::create(
        &mut builder,
        &channel_float32_mismatched::ChannelFloat32Args {
            name: Some(name),
            values: Some(values),
        },
    );
    builder.finish_minimal(root);

    let mut encoded_bytes = encode(&compiled, builder.finished_data());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn multiplies_the_value_of_a_pair_with_a_factor() {
    const FACTOR: u32 = 1000;
    const MICROSEC: u32 = 123_456;

    let overlays = overlays::parse(overlays::TIME_SCALED);
    let compiled = compile_with(&overlays, schemas::TIME, messages::TIME).expect("compiles");
    let flatbuffer = Time {
        sec: 1_700_000_000,
        nanosec: MICROSEC,
    }
    .to_flatbuffer();

    let mut encoded_bytes = encode(&compiled, &flatbuffer);

    let message = Time {
        sec: 1_700_000_000,
        nanosec: MICROSEC * FACTOR,
    };
    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn refuses_a_product_outside_the_range_of_its_member() {
    let overlays = overlays::parse(overlays::TIME_SCALED);
    let compiled = compile_with(&overlays, schemas::TIME, messages::TIME).expect("compiles");
    let flatbuffer = Time {
        sec: 0,
        nanosec: u32::MAX,
    }
    .to_flatbuffer();
    let mut cdr: Vec<u8> = Vec::new();

    let mut writer = writer::Writer::new(cdr.forward()).expect("starts the CDR");

    let error =
        translator::flatbuffer_to_cdr(&compiled, &flatbuffer, &mut writer).expect_err("refuses");

    assert_that!(error, eq FormatError::Write(cdr::WriteError::OutOfRange));
}

#[test]
fn writes_the_constant_of_a_member() {
    const NANOSEC: u32 = 5;
    const IGNORED_NANOSEC: u32 = 999;

    let overlays = overlays::parse(overlays::TIME_CONSTANT_MEMBER);
    let compiled = compile_with(&overlays, schemas::TIME, messages::TIME).expect("compiles");
    let flatbuffer = Time {
        sec: 1_700_000_000,
        nanosec: IGNORED_NANOSEC,
    }
    .to_flatbuffer();

    let mut encoded_bytes = encode(&compiled, &flatbuffer);

    let message = Time {
        sec: 1_700_000_000,
        nanosec: NANOSEC,
    };
    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_the_constant_string_of_a_member() {
    const FRAME_ID: &str = "map";
    const IGNORED_FRAME_ID: &str = "base_link";

    let overlays = overlays::parse(overlays::HEADER_CONSTANTS);
    let compiled = compile_with(&overlays, schemas::HEADER, messages::HEADER).expect("compiles");
    let stamp = Time {
        sec: 1_700_000_000,
        nanosec: 123_456_789,
    };
    let flatbuffer = Header {
        stamp: stamp.clone(),
        frame_id: IGNORED_FRAME_ID.into(),
    }
    .to_flatbuffer();

    let mut encoded_bytes = encode(&compiled, &flatbuffer);

    let message = Header {
        stamp,
        frame_id: FRAME_ID.into(),
    };
    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn writes_the_constant_member_of_a_message_that_a_struct_holds() {
    const NANOSEC: u32 = 5;
    const IGNORED_NANOSEC: u32 = 999;
    const FRAME_ID: &str = "base_link";

    let overlays = overlays::parse(overlays::TIME_CONSTANT_MEMBER);
    let compiled =
        compile_with(&overlays, schemas::HEADER_STRUCT, messages::HEADER).expect("compiles");
    let flatbuffer = header_flatbuffer_with_a_struct_stamp(&Header {
        stamp: Time {
            sec: 1_700_000_000,
            nanosec: IGNORED_NANOSEC,
        },
        frame_id: FRAME_ID.into(),
    });

    let mut encoded_bytes = encode(&compiled, &flatbuffer);

    let message = Header {
        stamp: Time {
            sec: 1_700_000_000,
            nanosec: NANOSEC,
        },
        frame_id: FRAME_ID.into(),
    };
    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn reads_the_fields_of_a_nested_table_a_path_leads_to() {
    let overlays = overlays::parse(overlays::TIME_NESTED);
    let compiled = compile_with(&overlays, schemas::TIME_NESTED, messages::TIME).expect("compiles");
    let message = Time {
        sec: 1_700_000_000,
        nanosec: 123_456_789,
    };
    let mut builder = FlatBufferBuilder::new();
    let parts = time_nested::Parts::create(
        &mut builder,
        &time_nested::PartsArgs {
            sec: message.sec,
            nanosec: message.nanosec,
        },
    );
    let root =
        time_nested::Time::create(&mut builder, &time_nested::TimeArgs { parts: Some(parts) });
    builder.finish_minimal(root);

    let mut encoded_bytes = encode(&compiled, builder.finished_data());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}

#[test]
fn reads_the_fields_of_a_nested_struct_a_path_leads_to() {
    let overlays = overlays::parse(overlays::TIME_NESTED);
    let compiled =
        compile_with(&overlays, schemas::TIME_NESTED_STRUCT, messages::TIME).expect("compiles");
    let message = Time {
        sec: 1_700_000_000,
        nanosec: 123_456_789,
    };
    let mut builder = FlatBufferBuilder::new();
    let parts = time_nested_struct::Parts::new(message.sec, message.nanosec);
    let root = time_nested_struct::Time::create(
        &mut builder,
        &time_nested_struct::TimeArgs {
            parts: Some(&parts),
        },
    );
    builder.finish_minimal(root);

    let mut encoded_bytes = encode(&compiled, builder.finished_data());

    let rmw_bytes = serialize(&message);
    assert_that!(encoded_bytes.len(), le rmw_bytes.len());
    encoded_bytes.resize(rmw_bytes.len(), 0);
    assert_that!(encoded_bytes, eq rmw_bytes);
}
