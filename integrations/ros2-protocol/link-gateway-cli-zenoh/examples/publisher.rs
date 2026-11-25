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

use common::{StringByte, encode_string, topic_name};
use iceoryx2::prelude::*;

const CYCLE_TIME: Duration = Duration::from_millis(100);
const INITIAL_MAX_PAYLOAD_SIZE: usize = 64;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    let count: u64 = std::env::args().nth(1).unwrap_or_default().parse()?;
    let node = NodeBuilder::new().create::<ipc::Service>()?;
    let service = node
        .service_builder(&topic_name().as_str().try_into()?)
        .publish_subscribe::<[StringByte]>()
        .open_or_create()?;
    let publisher = service
        .publisher_builder()
        .initial_max_slice_len(INITIAL_MAX_PAYLOAD_SIZE)
        .allocation_strategy(AllocationStrategy::PowerOfTwo)
        .create()?;

    let mut sent = 0;
    while sent < count && node.wait(CYCLE_TIME).is_ok() {
        sent += 1;
        let text = format!("hello iox2 {sent}");
        let bytes = encode_string(&text);
        let sample = publisher.loan_slice_uninit(bytes.len())?;
        sample.write_from_fn(|i| StringByte(bytes[i])).send()?;
        println!("TX {sent} {text}");
    }
    println!("SENT {sent}");
    Ok(())
}
