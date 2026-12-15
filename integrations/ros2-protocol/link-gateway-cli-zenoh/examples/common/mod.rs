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

use std::sync::OnceLock;

use iceoryx2::prelude::*;

pub const SERVICE_NAME: &str = "ros2://services/add_two_ints";

const CDR_LE_HEADER: [u8; 4] = [0, 1, 0, 0];
const LENGTH_SIZE: usize = 4;
const INT_SIZE: usize = 8;

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct StringByte(pub u8);

unsafe impl ZeroCopySend for StringByte {
    unsafe fn type_name() -> &'static str {
        static TYPE_NAME: OnceLock<String> = OnceLock::new();
        TYPE_NAME.get_or_init(|| std::env::var("ROS_TYPE").unwrap_or("std_msgs/msg/String".into()))
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct RequestByte(pub u8);

unsafe impl ZeroCopySend for RequestByte {
    unsafe fn type_name() -> &'static str {
        "example_interfaces/srv/AddTwoInts_Request"
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct ResponseByte(pub u8);

unsafe impl ZeroCopySend for ResponseByte {
    unsafe fn type_name() -> &'static str {
        "example_interfaces/srv/AddTwoInts_Response"
    }
}

pub fn topic_name() -> String {
    format!(
        "ros2://topics/{}",
        std::env::var("TOPIC").unwrap_or("chatter".into())
    )
}

pub fn encode_string(text: &str) -> Vec<u8> {
    let mut bytes = CDR_LE_HEADER.to_vec();
    bytes.extend_from_slice(&((text.len() + 1) as u32).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    bytes
}

pub fn decode_string(bytes: &[u8]) -> Option<String> {
    let start = CDR_LE_HEADER.len() + LENGTH_SIZE;
    let len = u32::from_le_bytes(bytes.get(CDR_LE_HEADER.len()..start)?.try_into().ok()?) as usize;
    let text = bytes.get(start..start + len.checked_sub(1)?)?;
    Some(String::from_utf8_lossy(text).to_string())
}

pub fn encode_ints(ints: &[i64]) -> Vec<u8> {
    let mut bytes = CDR_LE_HEADER.to_vec();
    for int in ints {
        bytes.extend_from_slice(&int.to_le_bytes());
    }
    bytes
}

pub fn decode_int(bytes: &[u8], index: usize) -> Option<i64> {
    let start = CDR_LE_HEADER.len() + INT_SIZE * index;
    Some(i64::from_le_bytes(
        bytes.get(start..start + INT_SIZE)?.try_into().ok()?,
    ))
}
