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
use iceoryx2_integrations_ros2_protocol_examples::request_response::{
    AddTwoIntsRequestByte, AddTwoIntsResponseByte, decode_request, encode_response,
};

const CYCLE_TIME: Duration = Duration::from_millis(100);
const INITIAL_MAX_PAYLOAD_SIZE: usize = 32;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    set_log_level_from_env_or(LogLevel::Info);

    let node = NodeBuilder::new().create::<ipc::Service>()?;

    let service = node
        .service_builder(&"ros2://services/add_two_ints".try_into()?)
        .request_response::<[AddTwoIntsRequestByte], [AddTwoIntsResponseByte]>()
        .open_or_create()?;

    let server = service
        .server_builder()
        .initial_max_slice_len(INITIAL_MAX_PAYLOAD_SIZE)
        .create()?;

    coutln!("Server ready to receive requests!");

    while node.wait(CYCLE_TIME).is_ok() {
        while let Some(active_request) = server.receive()? {
            let Some((a, b)) = decode_request(active_request.payload()) else {
                continue;
            };
            coutln!("received request: {a} + {b}");

            let response = encode_response(a + b);
            active_request
                .loan_slice_uninit(response.len())?
                .write_from_slice(&response)
                .send()?;
            coutln!("  send response: {}", a + b);
        }
    }

    coutln!("exit");

    Ok(())
}
