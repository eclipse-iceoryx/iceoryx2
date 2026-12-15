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

pub mod common;

use core::time::Duration;

use common::{RequestByte, ResponseByte, SERVICE_NAME, decode_int, encode_ints};
use iceoryx2::prelude::*;

const CYCLE_TIME: Duration = Duration::from_millis(5);
const INITIAL_MAX_PAYLOAD_SIZE: usize = 32;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    let node = NodeBuilder::new().create::<ipc::Service>()?;
    let service = node
        .service_builder(&SERVICE_NAME.try_into()?)
        .request_response::<[RequestByte], [ResponseByte]>()
        .open_or_create()?;
    let server = service
        .server_builder()
        .initial_max_slice_len(INITIAL_MAX_PAYLOAD_SIZE)
        .allocation_strategy(AllocationStrategy::PowerOfTwo)
        .create()?;
    println!("SERVER READY");

    let mut served = 0;
    while node.wait(CYCLE_TIME).is_ok() {
        while let Some(active_request) = server.receive()? {
            let bytes: Vec<u8> = active_request.payload().iter().map(|byte| byte.0).collect();
            let (Some(a), Some(b)) = (decode_int(&bytes, 0), decode_int(&bytes, 1)) else {
                println!("BAD REQUEST {bytes:02x?}");
                continue;
            };
            let reply = encode_ints(&[a + b]);
            let response = active_request.loan_slice_uninit(reply.len())?;
            response.write_from_fn(|i| ResponseByte(reply[i])).send()?;
            served += 1;
            println!("SERVED {served} a={a} b={b} sum={}", a + b);
        }
    }
    Ok(())
}
