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
const OPEN_RETRY_TIME: Duration = Duration::from_millis(200);
const INITIAL_MAX_PAYLOAD_SIZE: usize = 32;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    let count: i64 = std::env::args().nth(1).unwrap_or_default().parse()?;
    let node = NodeBuilder::new().create::<ipc::Service>()?;
    let service = loop {
        match node
            .service_builder(&SERVICE_NAME.try_into()?)
            .request_response::<[RequestByte], [ResponseByte]>()
            .open()
        {
            Ok(service) => break service,
            Err(_) => {
                node.wait(OPEN_RETRY_TIME)?;
            }
        }
    };
    println!("OPENED");
    let client = service
        .client_builder()
        .initial_max_slice_len(INITIAL_MAX_PAYLOAD_SIZE)
        .allocation_strategy(AllocationStrategy::PowerOfTwo)
        .create()?;

    let (mut answered, mut correct, mut extra) = (0, 0, 0);
    for i in 1..=count {
        let (a, b) = (i, 2 * i);
        let bytes = encode_ints(&[a, b]);
        let request = client.loan_slice_uninit(bytes.len())?;
        let pending_response = request.write_from_fn(|n| RequestByte(bytes[n])).send()?;
        println!("TX {i} a={a} b={b}");

        let mut responses = 0;
        loop {
            let connected = pending_response.is_connected();
            while let Some(response) = pending_response.receive()? {
                let bytes: Vec<u8> = response.payload().iter().map(|byte| byte.0).collect();
                let sum = decode_int(&bytes, 0);
                responses += 1;
                println!("RX {i} #{responses} sum={sum:?} expected={}", a + b);
                if responses > 1 {
                    extra += 1;
                    continue;
                }
                answered += 1;
                if sum == Some(a + b) {
                    correct += 1;
                }
            }
            if !connected {
                break;
            }
            node.wait(CYCLE_TIME)?;
        }
    }
    println!("SENT {count} ANSWERED {answered} CORRECT {correct} EXTRA_RESPONSES {extra}");
    Ok(())
}
