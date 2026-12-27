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

use iceoryx2::prelude::*;

const CDR_LE_HEADER: [u8; 4] = [0, 1, 0, 0];

/// The payload is a byte slice holding the CDR of a `std_msgs/msg/String`.
#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct StringByte(pub u8);

unsafe impl ZeroCopySend for StringByte {
    unsafe fn type_name() -> &'static str {
        "std_msgs/msg/String"
    }
}

/// The CDR of a `std_msgs/msg/String`: the encapsulation header, the length
/// of the text including its terminating zero, the text and the zero.
pub fn encode(text: &str) -> Vec<StringByte> {
    let length = (text.len() as u32 + 1).to_le_bytes();
    CDR_LE_HEADER
        .iter()
        .chain(&length)
        .chain(text.as_bytes())
        .chain(&[0])
        .copied()
        .map(StringByte)
        .collect()
}

/// The text of the CDR of a `std_msgs/msg/String`.
pub fn decode(payload: &[StringByte]) -> Option<String> {
    let bytes: Vec<u8> = payload.iter().map(|byte| byte.0).collect();
    let (length, text) = bytes.get(CDR_LE_HEADER.len()..)?.split_first_chunk()?;
    let length = u32::from_le_bytes(*length) as usize;
    let text = text.get(..length.checked_sub(1)?)?;
    String::from_utf8(text.to_vec()).ok()
}
