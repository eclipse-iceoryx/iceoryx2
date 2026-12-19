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
use std::{
    io::Write,
    time::{Duration, Instant},
};
fn event(value: serde_json::Value) {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::var("IOX2_IPC_DIAGNOSTICS").unwrap())
        .unwrap();
    writeln!(f, "{value}").unwrap();
}
fn main() {
    let prefix = std::env::var("IOX2_IPC_STRESS_PREFIX").unwrap();
    assert!(prefix.starts_with("iox2_stress_"));
    let name = std::env::var("IOX2_IPC_TEST_SERVICE").unwrap();
    assert!(name.starts_with("stress_"));
    event(serde_json::json!({"event":"process_start","pid":std::process::id()}));
    let mut config = Config::default();
    config.global.prefix = FileName::new(prefix.as_bytes()).unwrap();
    let start = Instant::now();
    let node = NodeBuilder::new()
        .config(&config)
        .create::<ipc::Service>()
        .unwrap();
    event(serde_json::json!({"event":"node_created","elapsed_ms":start.elapsed().as_millis()}));
    if let Ok(gate) = std::env::var("IOX2_IPC_STRESS_GATE") {
        event(serde_json::json!({"event":"waiting_gate"}));
        while !std::path::Path::new(&gate).exists() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    event(serde_json::json!({"event":"opening"}));
    let start = Instant::now();
    let service = match node
        .service_builder(&ServiceName::new(&name).unwrap())
        .publish_subscribe::<[u8; 4096]>()
        .max_publishers(16)
        .max_subscribers(16)
        .open_or_create()
    {
        Ok(s) => s,
        Err(e) => {
            event(
                serde_json::json!({"event":"open_failed","error":format!("{e:?}"),"elapsed_ms":start.elapsed().as_millis()}),
            );
            std::process::exit(2);
        }
    };
    let publisher = service.publisher_builder().create().unwrap();
    let subscriber = service.subscriber_builder().create().unwrap();
    event(
        serde_json::json!({"event":"connected","service":name,"elapsed_ms":start.elapsed().as_millis()}),
    );
    let until = Instant::now()
        + Duration::from_millis(
            std::env::var("IOX2_IPC_STRESS_HOLD_MS")
                .unwrap_or("300".into())
                .parse()
                .unwrap(),
        );
    let mut received = 0;
    while Instant::now() < until {
        publisher.send_copy([42; 4096]).unwrap();
        while subscriber.receive().unwrap().is_some() {
            received += 1;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    event(serde_json::json!({"event":"completed","received":received}));
    assert!(received > 0);
}
