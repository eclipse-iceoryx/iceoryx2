// Copyright (c) 2024 Contributors to the Eclipse Foundation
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

use iceoryx2::{node::NodeView, prelude::*};
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_testing::*;

#[test]
fn setting_executable_name_works() {
    type Service = local::Service;

    let executable_name = FileName::new(b"all-glory-to-the-hypnotoad").unwrap();

    let test = Test::<Service>::new();
    let node = unsafe {
        NodeBuilder::new()
            .config(test.config())
            .__internal_set_executable(&executable_name)
            .create::<Service>()
            .unwrap()
    };

    let mut node_found = false;
    Node::<Service>::list(node.config(), |node_state| {
        match node_state {
            NodeState::<Service>::Alive(ref view) => {
                assert_that!(
                    *view.details().as_ref().unwrap().executable(),
                    eq(executable_name)
                );
                node_found = true;
            }
            _ => (),
        }
        CallbackProgression::Continue
    })
    .unwrap();

    assert_that!(node_found, eq(true))
}
