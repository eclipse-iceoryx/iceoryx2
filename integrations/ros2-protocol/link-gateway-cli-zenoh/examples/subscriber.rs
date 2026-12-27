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
use std::collections::HashSet;

use common::{StringByte, decode_string, topic_name};
use iceoryx2::prelude::*;

const CYCLE_TIME: Duration = Duration::from_millis(5);

fn main() -> Result<(), Box<dyn core::error::Error>> {
    let count: usize = std::env::args().nth(1).unwrap_or_default().parse()?;
    let node = NodeBuilder::new().create::<ipc::Service>()?;
    let service = node
        .service_builder(&topic_name().as_str().try_into()?)
        .publish_subscribe::<[StringByte]>()
        .open_or_create()?;
    let subscriber = service.subscriber_builder().create()?;
    println!("SUBSCRIBED");

    let mut received = 0;
    let mut distinct = HashSet::new();
    while received < count && node.wait(CYCLE_TIME).is_ok() {
        while let Some(sample) = subscriber.receive()? {
            let bytes: Vec<u8> = sample.payload().iter().map(|byte| byte.0).collect();
            let text = decode_string(&bytes);
            received += 1;
            println!("RX {received} {text:?}");
            distinct.insert(text);
        }
    }
    println!("RECEIVED {received} DISTINCT {}", distinct.len());
    Ok(())
}
