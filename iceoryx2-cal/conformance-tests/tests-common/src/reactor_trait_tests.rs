// Copyright (c) 2025 Contributors to the Eclipse Foundation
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

use iceoryx2_bb_testing::instantiate_conformance_tests_with_module;

instantiate_conformance_tests_with_module!(
    posix_select,
    iceoryx2_cal_conformance_tests::reactor_trait,
    iceoryx2_cal::reactor::posix_select::Reactor,
    iceoryx2_cal::clock::posix::PosixClock<iceoryx2_cal::event::UnixDatagramShmCountingBitSet>
);

instantiate_conformance_tests_with_module!(
    posix_select_simulation_clock,
    iceoryx2_cal_conformance_tests::reactor_trait,
    iceoryx2_cal::reactor::posix_select::Reactor,
    iceoryx2_cal::clock::testable_simulation_clock::TestableSimulationClock<
        iceoryx2_cal::event::UnixDatagramShmCountingBitSet,
        iceoryx2_cal::dynamic_storage::posix_shared_memory::PosixShmDynamicStorageFamily,
    >
);

#[cfg(target_os = "linux")]
instantiate_conformance_tests_with_module!(
    epoll,
    iceoryx2_cal_conformance_tests::reactor_trait,
    iceoryx2_cal::reactor::epoll::EpollReactor,
    iceoryx2_cal::clock::posix::PosixClock<iceoryx2_cal::event::UnixDatagramShmCountingBitSet>
);

#[cfg(target_os = "linux")]
instantiate_conformance_tests_with_module!(
    epoll_simulation_clock,
    iceoryx2_cal_conformance_tests::reactor_trait,
    iceoryx2_cal::reactor::epoll::EpollReactor,
    iceoryx2_cal::clock::testable_simulation_clock::TestableSimulationClock<
        iceoryx2_cal::event::UnixDatagramShmCountingBitSet,
        iceoryx2_cal::dynamic_storage::posix_shared_memory::PosixShmDynamicStorageFamily,
    >
);
