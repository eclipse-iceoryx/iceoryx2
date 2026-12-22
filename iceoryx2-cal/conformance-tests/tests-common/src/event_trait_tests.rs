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
use iceoryx2_cal::clock::{posix::PosixClock, testable_simulation_clock::TestableSimulationClock};
use iceoryx2_cal::dynamic_storage::{
    posix_shared_memory::PosixShmDynamicStorageFamily,
    process_local::ProcessLocalDynamicStorageFamily,
};
use iceoryx2_cal::event::{
    NamedPipeBitSet, NamedPipeCountingBitSet, SemaphoreShmBitSet, SemaphoreShmCountingBitSet,
    SocketPairBitSet, SocketPairCountingBitSet, UnixDatagramShmBitSet,
    UnixDatagramShmCountingBitSet,
};

// semaphore is implemented in the platform abstraction layer with WaitOnAddress
// on Windows that comes with some problems
#[cfg(not(target_os = "windows"))]
instantiate_conformance_tests_with_module!(
    semaphore_shared_memory_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    SemaphoreShmBitSet,
    PosixClock<SemaphoreShmBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        SemaphoreShmBitSet,
        PosixClock<SemaphoreShmBitSet>,
    >
);

instantiate_conformance_tests_with_module!(
    unix_datagram_shared_memory_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    UnixDatagramShmBitSet,
    PosixClock<UnixDatagramShmBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        UnixDatagramShmBitSet, PosixClock<UnixDatagramShmBitSet>
    >
);

instantiate_conformance_tests_with_module!(
    unix_datagram_shared_memory_bitset_simulation_clock,
    iceoryx2_cal_conformance_tests::event_trait,
    UnixDatagramShmBitSet,
    TestableSimulationClock<UnixDatagramShmBitSet, PosixShmDynamicStorageFamily>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::TestableSimulationClockTests<
        UnixDatagramShmBitSet,
        TestableSimulationClock<UnixDatagramShmBitSet, PosixShmDynamicStorageFamily>,
        PosixShmDynamicStorageFamily,
    >
);

instantiate_conformance_tests_with_module!(
    socket_pair_process_local_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    SocketPairBitSet,
    PosixClock<SocketPairBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        SocketPairBitSet,
        PosixClock<SocketPairBitSet>,
    >
);

instantiate_conformance_tests_with_module!(
    socket_pair_process_local_bitset_simulation_clock,
    iceoryx2_cal_conformance_tests::event_trait,
    SocketPairBitSet,
    TestableSimulationClock<SocketPairBitSet, ProcessLocalDynamicStorageFamily>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::TestableSimulationClockTests<
        SocketPairBitSet,
        TestableSimulationClock<SocketPairBitSet, ProcessLocalDynamicStorageFamily>,
        ProcessLocalDynamicStorageFamily,
    >
);

// named pipe is currently not implemented for windows
// TODO #2046: Enable once named pipe has windows support
#[cfg(not(target_os = "windows"))]
instantiate_conformance_tests_with_module!(
    named_pipe_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    NamedPipeBitSet,
    PosixClock<NamedPipeBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        NamedPipeBitSet, PosixClock<NamedPipeBitSet>,
    >
);

// named pipe is currently not implemented for windows
// TODO #2046: Enable once named pipe has windows support
#[cfg(not(target_os = "windows"))]
instantiate_conformance_tests_with_module!(
    named_pipe_bitset_simulation_clock,
    iceoryx2_cal_conformance_tests::event_trait,
    NamedPipeBitSet,
    TestableSimulationClock<NamedPipeBitSet, PosixShmDynamicStorageFamily>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::TestableSimulationClockTests<
        NamedPipeBitSet,
        TestableSimulationClock<NamedPipeBitSet, PosixShmDynamicStorageFamily>,
        PosixShmDynamicStorageFamily,
    >
);

// semaphore is implemented in the platform abstraction layer with WaitOnAddress
// on Windows that comes with some problems
#[cfg(not(target_os = "windows"))]
instantiate_conformance_tests_with_module!(
    semaphore_shared_memory_counting_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    SemaphoreShmCountingBitSet,
    PosixClock<SemaphoreShmCountingBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        SemaphoreShmCountingBitSet, PosixClock<SemaphoreShmCountingBitSet>
    >
);

instantiate_conformance_tests_with_module!(
    unix_datagram_shared_memory_counting_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    UnixDatagramShmCountingBitSet,
    PosixClock<UnixDatagramShmCountingBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        UnixDatagramShmCountingBitSet, PosixClock<UnixDatagramShmCountingBitSet>
    >
);

instantiate_conformance_tests_with_module!(
    unix_datagram_shared_memory_counting_bitset_simulation_clock,
    iceoryx2_cal_conformance_tests::event_trait,
    UnixDatagramShmCountingBitSet,
    TestableSimulationClock<UnixDatagramShmCountingBitSet, PosixShmDynamicStorageFamily>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::TestableSimulationClockTests<
        UnixDatagramShmCountingBitSet,
        TestableSimulationClock<UnixDatagramShmCountingBitSet, PosixShmDynamicStorageFamily>,
        PosixShmDynamicStorageFamily,
    >
);

instantiate_conformance_tests_with_module!(
    socket_pair_process_local_counting_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    SocketPairCountingBitSet,
    PosixClock<SocketPairCountingBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        SocketPairCountingBitSet, PosixClock<SocketPairCountingBitSet>
    >
);

instantiate_conformance_tests_with_module!(
    socket_pair_process_local_counting_bitset_simulation_clock,
    iceoryx2_cal_conformance_tests::event_trait,
    SocketPairCountingBitSet,
    TestableSimulationClock<SocketPairCountingBitSet, ProcessLocalDynamicStorageFamily>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::TestableSimulationClockTests<
        SocketPairCountingBitSet,
        TestableSimulationClock<SocketPairCountingBitSet, ProcessLocalDynamicStorageFamily>,
        ProcessLocalDynamicStorageFamily,
    >
);

// named pipe is currently not implemented for windows
// TODO #2046: Enable once named pipe has windows support
#[cfg(not(target_os = "windows"))]
instantiate_conformance_tests_with_module!(
    named_pipe_counting_bitset,
    iceoryx2_cal_conformance_tests::event_trait,
    NamedPipeCountingBitSet,
    PosixClock<NamedPipeCountingBitSet>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::PosixClockTest<
        NamedPipeCountingBitSet, PosixClock<NamedPipeCountingBitSet>
    >
);

// named pipe is currently not implemented for windows
// TODO #2046: Enable once named pipe has windows support
#[cfg(not(target_os = "windows"))]
instantiate_conformance_tests_with_module!(
    named_pipe_counting_bitset_simulation_clock,
    iceoryx2_cal_conformance_tests::event_trait,
    NamedPipeCountingBitSet,
    TestableSimulationClock<NamedPipeCountingBitSet, PosixShmDynamicStorageFamily>,
    iceoryx2_cal_conformance_tests::event_trait::event_trait::TestableSimulationClockTests<
        NamedPipeCountingBitSet,
        TestableSimulationClock<NamedPipeCountingBitSet, PosixShmDynamicStorageFamily>,
        PosixShmDynamicStorageFamily,
    >
);
