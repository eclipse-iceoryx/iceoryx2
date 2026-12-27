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

pub const CAMERA_CALIBRATION: &[u8] = include_bytes!("foxglove/CameraCalibration.bfbs");
pub const COMPRESSED_IMAGE: &[u8] = include_bytes!("foxglove/CompressedImage.bfbs");
pub const FRAME_TRANSFORM: &[u8] = include_bytes!("foxglove/FrameTransform.bfbs");
pub const FRAME_TRANSFORMS: &[u8] = include_bytes!("foxglove/FrameTransforms.bfbs");
pub const LOCATION_FIX: &[u8] = include_bytes!("foxglove/LocationFix.bfbs");
pub const LOG: &[u8] = include_bytes!("foxglove/Log.bfbs");
pub const ODOMETRY: &[u8] = include_bytes!("foxglove/Odometry.bfbs");
pub const POINT3_IN_FRAME: &[u8] = include_bytes!("foxglove/Point3InFrame.bfbs");
pub const POSE_IN_FRAME: &[u8] = include_bytes!("foxglove/PoseInFrame.bfbs");
pub const POSES_IN_FRAME: &[u8] = include_bytes!("foxglove/PosesInFrame.bfbs");
pub const RAW_IMAGE: &[u8] = include_bytes!("foxglove/RawImage.bfbs");

#[path = "foxglove/CameraCalibration_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod camera_calibration;

#[path = "foxglove/CompressedImage_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod compressed_image;

#[path = "foxglove/FrameTransform_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod frame_transform;

#[path = "foxglove/FrameTransforms_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod frame_transforms;

#[path = "foxglove/LocationFix_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod location_fix;

#[path = "foxglove/Log_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod log;

#[path = "foxglove/Odometry_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod odometry;

#[path = "foxglove/Point3InFrame_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod point3_in_frame;

#[path = "foxglove/PoseInFrame_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod pose_in_frame;

#[path = "foxglove/PosesInFrame_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod poses_in_frame;

#[path = "foxglove/RawImage_generated.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
pub mod raw_image;
