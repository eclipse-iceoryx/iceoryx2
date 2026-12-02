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

use iceoryx2::testing::*;
use iceoryx2::{
    node::NodeBuilder,
    service::{Service, ipc_simulated_clock},
};
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_posix::file::AccessMode;
use iceoryx2_bb_system_types::file_name::FileName;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_cal::clock::simulation_clock::SimulationClockState;
use iceoryx2_cal::clock::*;
use iceoryx2_cal::dynamic_storage::{DynamicStorage, DynamicStorageBuilder};
use iceoryx2_cal::named_concept::NamedConceptBuilder;

#[test]
fn simulation_time_controller_can_be_recovered_when_owner_crashes() {
    type ServiceType = ipc_simulated_clock::Service;
    let global_config = generate_isolated_config();
    let clock_config = clock_config::<ServiceType>(&global_config);

    let bad_node = NodeBuilder::new()
        .config(&global_config)
        .create::<ServiceType>()
        .unwrap();
    let _time_controller = bad_node.time_controller().unwrap();

    let good_node = NodeBuilder::new()
        .config(&global_config)
        .create::<ServiceType>()
        .unwrap();

    // only one node can hold the time controller
    let time_controller = good_node.time_controller();
    assert_that!(time_controller, is_err);
    assert_that!(time_controller.err(),
        eq Some(TimeControllerBuilderOpenOrCreateError::AlreadyOpenedByAnotherInstance));

    bad_node.abandon();

    let time_controller = good_node.time_controller();
    assert_that!(time_controller, is_ok);

    // cleanup clock state
    if let Ok(s) =
        <<ServiceType as Service>::DynamicStorage<SimulationClockState> as DynamicStorage<
            SimulationClockState,
        >>::Builder::new(&unsafe { FileName::new_unchecked_const(b"iceoryx2") })
        .config(&clock_config.get_storage_config())
        .open(AccessMode::ReadWrite)
    {
        s.acquire_ownership();
    }
}
