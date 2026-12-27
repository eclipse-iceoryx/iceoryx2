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
use iceoryx2::service::static_config::messaging_pattern::MessagingPattern;

fn main() -> Result<(), Box<dyn core::error::Error>> {
    set_log_level_from_env_or(LogLevel::Info);

    ipc::Service::list(Config::global_config(), |service| {
        let details = match service {
            Ok(service) => service.static_details,
            Err(error) => {
                eprintln!("Unable to acquire service details: {error}");
                return CallbackProgression::Continue;
            }
        };
        if !details.name().as_str().starts_with("ros2://") {
            return CallbackProgression::Continue;
        }

        coutln!("{}", details.name());
        coutln!("  messaging pattern: {}", details.messaging_pattern());
        match details.messaging_pattern() {
            MessagingPattern::PublishSubscribe(config) => {
                let payload = &config.message_type_details().payload;
                coutln!("  payload type: {}", payload.type_name());
            }
            MessagingPattern::RequestResponse(config) => {
                let request = &config.request_message_type_details().payload;
                let response = &config.response_message_type_details().payload;
                coutln!("  request type: {}", request.type_name());
                coutln!("  response type: {}", response.type_name());
            }
            _ => (),
        }

        CallbackProgression::Continue
    })?;

    Ok(())
}
