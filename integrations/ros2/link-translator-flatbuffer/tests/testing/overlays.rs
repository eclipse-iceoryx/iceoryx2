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

use iceoryx2_integrations_ros2_link_translator_flatbuffer::Overlays;

/// The overlays of the config `toml`.
pub fn parse(toml: &str) -> Overlays {
    let config = toml::from_str(toml).expect("is an overlay config");
    Overlays::new(config).expect("are overlays")
}

/// Pairs the `nanosec` of a time with the field `nsec`.
pub const TIME_RENAMED: &str = r#"
[[overlay]]
ros2 = "builtin_interfaces/msg/Time"
flatbuffer = "builtin_interfaces.msg.Time"
pairs = [{ ros2 = "nanosec", flatbuffer = "nsec" }]
"#;
