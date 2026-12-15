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
    AddTwoIntsRequestByte, AddTwoIntsResponseByte, decode_response, encode_request,
};

const CYCLE_TIME: Duration = Duration::from_secs(1);
const INITIAL_MAX_PAYLOAD_SIZE: usize = 32;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    set_log_level_from_env_or(LogLevel::Info);

    let node = NodeBuilder::new().create::<ipc::Service>()?;

    let service = node
        .service_builder(&"ros2://services/add_two_ints".try_into()?)
        .request_response::<[AddTwoIntsRequestByte], [AddTwoIntsResponseByte]>()
        .open_or_create()?;

    let client = service
        .client_builder()
        .initial_max_slice_len(INITIAL_MAX_PAYLOAD_SIZE)
        .create()?;

    let mut counter: i64 = 1;

    let request = encode_request(counter, counter);
    coutln!("send request: {counter} + {counter} ...");
    let mut pending_response = client
        .loan_slice_uninit(request.len())?
        .write_from_slice(&request)
        .send()?;

    while node.wait(CYCLE_TIME).is_ok() {
        while let Some(response) = pending_response.receive()? {
            if let Some(sum) = decode_response(response.payload()) {
                coutln!("  received response: {sum}");
            }
        }

        counter += 1;
        let request = encode_request(counter, counter);
        coutln!("send request: {counter} + {counter} ...");
        pending_response = client
            .loan_slice_uninit(request.len())?
            .write_from_slice(&request)
            .send()?;
    }

    coutln!("exit");

    Ok(())
}
