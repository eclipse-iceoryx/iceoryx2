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
const INT_SIZE: usize = 8;

/// The request payload is a byte slice holding the CDR of an
/// `example_interfaces/srv/AddTwoInts` request.
#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct AddTwoIntsRequestByte(pub u8);

unsafe impl ZeroCopySend for AddTwoIntsRequestByte {
    unsafe fn type_name() -> &'static str {
        "example_interfaces/srv/AddTwoInts_Request"
    }
}

/// The response payload is a byte slice holding the CDR of an
/// `example_interfaces/srv/AddTwoInts` response.
#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct AddTwoIntsResponseByte(pub u8);

unsafe impl ZeroCopySend for AddTwoIntsResponseByte {
    unsafe fn type_name() -> &'static str {
        "example_interfaces/srv/AddTwoInts_Response"
    }
}

/// The CDR of a request: the encapsulation header followed by `a` and `b`.
pub fn encode_request(a: i64, b: i64) -> Vec<AddTwoIntsRequestByte> {
    encode_ints(&[a, b]).map(AddTwoIntsRequestByte).collect()
}

/// `a` and `b` of the CDR of a request.
pub fn decode_request(payload: &[AddTwoIntsRequestByte]) -> Option<(i64, i64)> {
    let bytes: Vec<u8> = payload.iter().map(|byte| byte.0).collect();
    Some((decode_int(&bytes, 0)?, decode_int(&bytes, 1)?))
}

/// The CDR of a response: the encapsulation header followed by `sum`.
pub fn encode_response(sum: i64) -> Vec<AddTwoIntsResponseByte> {
    encode_ints(&[sum]).map(AddTwoIntsResponseByte).collect()
}

/// `sum` of the CDR of a response.
pub fn decode_response(payload: &[AddTwoIntsResponseByte]) -> Option<i64> {
    let bytes: Vec<u8> = payload.iter().map(|byte| byte.0).collect();
    decode_int(&bytes, 0)
}

fn encode_ints(ints: &[i64]) -> impl Iterator<Item = u8> {
    CDR_LE_HEADER
        .into_iter()
        .chain(ints.iter().flat_map(|int| int.to_le_bytes()))
}

fn decode_int(bytes: &[u8], index: usize) -> Option<i64> {
    let start = CDR_LE_HEADER.len() + INT_SIZE * index;
    Some(i64::from_le_bytes(
        bytes.get(start..start + INT_SIZE)?.try_into().ok()?,
    ))
}
