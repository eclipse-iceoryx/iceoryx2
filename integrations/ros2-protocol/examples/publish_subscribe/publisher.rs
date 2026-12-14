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

use core::time::Duration;

use iceoryx2::prelude::*;
use iceoryx2_integrations_ros2_protocol_examples::publish_subscribe::{StringByte, encode};

const CYCLE_TIME: Duration = Duration::from_secs(1);
const INITIAL_MAX_PAYLOAD_SIZE: usize = 64;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    set_log_level_from_env_or(LogLevel::Info);

    let node = NodeBuilder::new().create::<ipc::Service>()?;

    let service = node
        .service_builder(&"ros2://topics/chatter".try_into()?)
        .publish_subscribe::<[StringByte]>()
        .open_or_create()?;

    let publisher = service
        .publisher_builder()
        .initial_max_slice_len(INITIAL_MAX_PAYLOAD_SIZE)
        .allocation_strategy(AllocationStrategy::PowerOfTwo)
        .create()?;

    let mut counter: u64 = 0;

    while node.wait(CYCLE_TIME).is_ok() {
        counter += 1;
        let text = format!("Hello from iceoryx2: {counter}");
        let payload = encode(&text);

        let sample = publisher.loan_slice_uninit(payload.len())?;
        let sample = sample.write_from_slice(&payload);

        sample.send()?;

        coutln!("Send \"{text}\" ...");
    }

    coutln!("exit");

    Ok(())
}
