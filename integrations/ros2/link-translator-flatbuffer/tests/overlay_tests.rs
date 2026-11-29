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
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_integrations_ros2_link_translator_flatbuffer::overlay::config::{
    Config, Constant, Overlay, Pair, Value,
};
use iceoryx2_integrations_ros2_link_translator_flatbuffer::overlay::{
    self, CreationError, Overlays,
};

const TIME_TYPE: &str = "builtin_interfaces/msg/Time";
const TIME_TABLE: &str = "foxglove.Time";
const LOG_TYPE: &str = "rcl_interfaces/msg/Log";
const LOG_TABLE: &str = "foxglove.Log";

fn parse(toml: &str) -> Config {
    toml::from_str(toml).expect("is a valid overlay config")
}

fn overlay(ros2: &str, flatbuffer: &str) -> Overlay {
    Overlay {
        ros2: ros2.to_string(),
        flatbuffer: flatbuffer.to_string(),
        pairs: Vec::new(),
        constants: Vec::new(),
    }
}

fn pair(ros2: &str, flatbuffer: &str) -> Pair {
    Pair {
        ros2: ros2.to_string(),
        flatbuffer: flatbuffer.to_string(),
        lossy: false,
        factor: None,
    }
}

fn config(overlays: Vec<Overlay>) -> Config {
    Config { overlays }
}

#[test]
fn the_rules_of_an_overlay_are_parsed() {
    let config = parse(
        r#"
        [[overlay]]
        ros2 = "rcl_interfaces/msg/Log"
        flatbuffer = "foxglove.Log"
        pairs = [
            { ros2 = "level", flatbuffer = "level", factor = 10 },
            { ros2 = "stamp.sec", flatbuffer = "timestamp.sec", lossy = true },
        ]
        constants = [
            { ros2 = "function", value = "" },
            { flatbuffer = "enabled", value = true },
            { flatbuffer = "weight", value = 1.5 },
            { flatbuffer = "count", value = 3 },
        ]
        "#,
    );

    assert_that!(config.overlays, len 1);
    let overlay = &config.overlays[0];
    assert_that!(overlay.ros2, eq LOG_TYPE);
    assert_that!(overlay.flatbuffer, eq LOG_TABLE);
    assert_that!(
        overlay.pairs,
        eq vec![
            Pair {
                factor: Some(10),
                ..pair("level", "level")
            },
            Pair {
                lossy: true,
                ..pair("stamp.sec", "timestamp.sec")
            },
        ]
    );
    assert_that!(
        overlay.constants,
        eq vec![
            Constant {
                ros2: Some("function".to_string()),
                flatbuffer: None,
                value: Value::String(String::new()),
            },
            Constant {
                ros2: None,
                flatbuffer: Some("enabled".to_string()),
                value: Value::Bool(true),
            },
            Constant {
                ros2: None,
                flatbuffer: Some("weight".to_string()),
                value: Value::Float(1.5),
            },
            Constant {
                ros2: None,
                flatbuffer: Some("count".to_string()),
                value: Value::Integer(3),
            },
        ]
    );
}

#[test]
fn the_rules_of_an_overlay_default_to_none() {
    let config = parse(
        r#"
        [[overlay]]
        ros2 = "builtin_interfaces/msg/Time"
        flatbuffer = "foxglove.Time"
        "#,
    );

    assert_that!(config.overlays, eq vec![overlay(TIME_TYPE, TIME_TABLE)]);
}

#[test]
fn the_overlay_of_a_pair_is_found() {
    let overlays = Overlays::new(config(vec![
        Overlay {
            pairs: vec![pair("nanosec", "nsec")],
            ..overlay(TIME_TYPE, TIME_TABLE)
        },
        Overlay {
            pairs: vec![pair("level", "severity")],
            ..overlay(LOG_TYPE, LOG_TABLE)
        },
    ]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(found.field("level"), eq Some("severity"));
    assert_that!(found.field("nanosec"), eq None);
}

#[test]
fn an_overlay_tells_the_lossy_members() {
    let overlays = Overlays::new(config(vec![Overlay {
        pairs: vec![
            Pair {
                lossy: true,
                ..pair("level", "severity")
            },
            pair("msg", "message"),
        ],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(found.lossy("level"), eq true);
    assert_that!(found.lossy("msg"), eq false);
    assert_that!(found.lossy("name"), eq false);
}

#[test]
fn an_overlay_tells_the_members_it_pairs() {
    let overlays = Overlays::new(config(vec![Overlay {
        pairs: vec![pair("level", "severity"), pair("msg", "message")],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(found.members().collect::<Vec<_>>(), eq vec!["level", "msg"]);
}

#[test]
fn a_pair_without_overlay_finds_none() {
    let overlays = Overlays::new(config(vec![overlay(TIME_TYPE, TIME_TABLE)])).expect("is valid");

    assert_that!(overlays.get(LOG_TYPE, LOG_TABLE).is_none(), eq true);
    assert_that!(overlays.get(TIME_TYPE, LOG_TABLE).is_none(), eq true);
}

#[test]
fn a_constant_on_both_sides_is_refused() {
    let result = Overlays::new(config(vec![Overlay {
        constants: vec![Constant {
            ros2: Some("function".to_string()),
            flatbuffer: Some("function".to_string()),
            value: Value::String(String::new()),
        }],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]));

    assert_that!(result.err(), eq Some(CreationError::AmbiguousConstant));
}

#[test]
fn a_constant_on_no_side_is_refused() {
    let result = Overlays::new(config(vec![Overlay {
        constants: vec![Constant {
            ros2: None,
            flatbuffer: None,
            value: Value::Integer(0),
        }],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]));

    assert_that!(result.err(), eq Some(CreationError::UnassignedConstant));
}

#[test]
fn a_factor_of_zero_is_refused() {
    let result = Overlays::new(config(vec![Overlay {
        pairs: vec![Pair {
            factor: Some(0),
            ..pair("level", "level")
        }],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]));

    assert_that!(result.err(), eq Some(CreationError::ZeroFactor));
}

#[test]
fn a_path_paired_twice_is_refused() {
    let result = Overlays::new(config(vec![Overlay {
        pairs: vec![pair("stamp", "timestamp"), pair("stamp", "time")],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]));

    assert_that!(result.err(), eq Some(CreationError::DuplicatePath));
}

#[test]
fn a_path_paired_and_made_constant_is_refused() {
    let result = Overlays::new(config(vec![Overlay {
        pairs: vec![pair("level", "level")],
        constants: vec![Constant {
            ros2: Some("level".to_string()),
            flatbuffer: None,
            value: Value::Integer(10),
        }],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]));

    assert_that!(result.err(), eq Some(CreationError::DuplicatePath));
}

#[test]
fn two_overlays_of_one_pair_are_refused() {
    let result = Overlays::new(config(vec![
        overlay(TIME_TYPE, TIME_TABLE),
        overlay(TIME_TYPE, TIME_TABLE),
    ]));

    assert_that!(result.err(), eq Some(CreationError::DuplicateOverlay));
}

#[test]
fn two_overlays_of_one_message_are_refused() {
    let result = Overlays::new(config(vec![
        overlay(TIME_TYPE, TIME_TABLE),
        overlay(TIME_TYPE, LOG_TABLE),
    ]));

    assert_that!(result.err(), eq Some(CreationError::DuplicateOverlay));
}

#[test]
fn two_overlays_of_one_table_are_refused() {
    let result = Overlays::new(config(vec![
        overlay(TIME_TYPE, TIME_TABLE),
        overlay(LOG_TYPE, TIME_TABLE),
    ]));

    assert_that!(result.err(), eq Some(CreationError::DuplicateOverlay));
}

#[test]
fn the_overlays_tell_the_message_of_a_table_and_the_table_of_a_message() {
    let overlays = Overlays::new(config(vec![overlay(TIME_TYPE, TIME_TABLE)])).expect("is valid");

    assert_that!(overlays.ros2(TIME_TABLE), eq Some(TIME_TYPE));
    assert_that!(overlays.flatbuffer(TIME_TYPE), eq Some(TIME_TABLE));
    assert_that!(overlays.ros2(LOG_TABLE), eq None);
    assert_that!(overlays.flatbuffer(LOG_TYPE), eq None);
}

#[test]
fn an_overlay_tells_the_factor_of_a_member() {
    const FACTOR: u32 = 10;

    let overlays = Overlays::new(config(vec![Overlay {
        pairs: vec![
            Pair {
                factor: Some(FACTOR),
                ..pair("level", "severity")
            },
            pair("msg", "message"),
        ],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(found.factor("level"), eq Some(FACTOR));
    assert_that!(found.factor("msg"), eq None);
    assert_that!(found.factor("name"), eq None);
}

#[test]
fn an_overlay_tells_the_constant_of_a_member() {
    let overlays = Overlays::new(config(vec![Overlay {
        constants: vec![
            Constant {
                ros2: Some("function".to_string()),
                flatbuffer: None,
                value: Value::String(String::new()),
            },
            Constant {
                ros2: None,
                flatbuffer: Some("enabled".to_string()),
                value: Value::Bool(true),
            },
        ],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(
        found.member_constant("function"),
        eq Some(&overlay::Value::String(String::new()))
    );
    assert_that!(found.member_constant("enabled"), eq None);
    assert_that!(found.member_constant("level"), eq None);
}

#[test]
fn an_overlay_tells_the_members_it_makes_constant() {
    let overlays = Overlays::new(config(vec![Overlay {
        pairs: vec![pair("level", "severity")],
        constants: vec![Constant {
            ros2: Some("function".to_string()),
            flatbuffer: None,
            value: Value::String(String::new()),
        }],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(found.members().collect::<Vec<_>>(), eq vec!["level", "function"]);
}

#[test]
fn an_overlay_tells_the_constant_of_a_field() {
    let overlays = Overlays::new(config(vec![Overlay {
        constants: vec![
            Constant {
                ros2: Some("function".to_string()),
                flatbuffer: None,
                value: Value::String(String::new()),
            },
            Constant {
                ros2: None,
                flatbuffer: Some("enabled".to_string()),
                value: Value::Bool(true),
            },
        ],
        ..overlay(LOG_TYPE, LOG_TABLE)
    }]))
    .expect("is valid");

    let found = overlays.get(LOG_TYPE, LOG_TABLE).expect("is found");

    assert_that!(found.field_constant("enabled"), eq Some(&overlay::Value::Bool(true)));
    assert_that!(found.field_constant("function"), eq None);
    assert_that!(found.constant_fields().collect::<Vec<_>>(), eq vec!["enabled"]);
}
