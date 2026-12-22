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

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::time::Duration;
use iceoryx2_bb_concurrency::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use iceoryx2_bb_lock_free::mpmc::robust_unique_index_set::OwnerId;
use iceoryx2_bb_posix::barrier::{BarrierBuilder, BarrierHandle};
use iceoryx2_bb_posix::clock::nanosleep;
use iceoryx2_bb_posix::file::AccessMode;
use iceoryx2_bb_posix::ipc_capable::Handle;
use iceoryx2_bb_posix::mutex::{Mutex, MutexBuilder, MutexHandle};
use iceoryx2_bb_posix::system_configuration::SystemInfo;
use iceoryx2_bb_posix::testing::generate_file_path;
use iceoryx2_bb_posix::thread::thread_scope;
use iceoryx2_bb_posix::unique_system_id;
use iceoryx2_bb_si_units::TimePoint;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing::watchdog::Watchdog;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_cal::clock::simulation_clock::*;
use iceoryx2_cal::clock::*;
use iceoryx2_cal::dynamic_storage::{DynamicStorage, DynamicStorageBuilder, DynamicStorageFamily};
use iceoryx2_cal::event::{
    Event, EventId, ListenerBuilder, ListenerWaitInterface, Notifier, NotifierBuilder,
    UnixDatagramShmCountingBitSet,
};
use iceoryx2_cal::named_concept::*;
use iceoryx2_cal::reactor::{Reactor, ReactorBuilder};
use iceoryx2_cal::testing::*;

type E = UnixDatagramShmCountingBitSet;
type S = iceoryx2_cal::dynamic_storage::posix_shared_memory::PosixShmDynamicStorageFamily;

struct TestFixture {
    name: FileName,
    config: TimeControllerConfig<S>,
    event_config: <E as NamedConceptMgmt>::Configuration,
    id: OwnerId,
}

impl TestFixture {
    fn new() -> Self {
        let storage_config = generate_isolated_config::<
            <<S as DynamicStorageFamily>::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration,
        >();
        Self {
            name: generate_file_path().file_name(),
            config: TimeControllerConfig::default()
                .storage_config(storage_config.clone())
                .capacity(100),
            event_config: generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>(),
            id: OwnerId::new(
                (unique_system_id::UniqueSystemId::new().unwrap().value() >> 64) as u64,
            )
            .unwrap(),
        }
    }

    fn name(&self) -> &FileName {
        &self.name
    }

    fn config(&self) -> &TimeControllerConfig<S> {
        &self.config
    }

    fn event_config(&self) -> &<E as NamedConceptMgmt>::Configuration {
        &self.event_config
    }

    fn owner_id(&self) -> OwnerId {
        self.id
    }
}

impl Drop for TestFixture {
    fn drop(&mut self) {
        cleanup_clock_state(self.name(), self.config());
    }
}

fn create_time_controller_config() -> TimeControllerConfig<S> {
    let storage_config = generate_isolated_config::<
        <<S as DynamicStorageFamily>::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration,
    >();
    TimeControllerConfig::default()
        .storage_config(storage_config)
        .capacity(10)
}

fn cleanup_clock_state(name: &FileName, config: &TimeControllerConfig<S>) {
    if let Ok(s) = <<S as DynamicStorageFamily>::Storage<SimulationClockState> as DynamicStorage<
        SimulationClockState,
    >>::Builder::new(name)
    .config(config.get_storage_config())
    .open(AccessMode::ReadWrite)
    {
        s.acquire_ownership();
    }
}

#[test]
fn named_concept_mgmt_is_correctly_implemented_for_simulation_time_controller() {
    let test = TestFixture::new();

    assert_that!(SimulationTimeController::<E, S>::list_cfg(test.config()).unwrap(), len 0);
    assert_that!(SimulationTimeController::<E, S>::does_exist_cfg(test.name(), test.config()).unwrap(), eq false);
    assert_that!(unsafe { SimulationTimeController::<E, S>::remove_cfg(test.name(), test.config()) }.unwrap(), eq false);

    let _sut = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .expect("time controller creation successful");

    assert_that!(SimulationTimeController::<E, S>::list_cfg(test.config()).unwrap(), len 1);
    assert_that!(SimulationTimeController::<E, S>::does_exist_cfg(test.name(), test.config()).unwrap(), eq true);
    assert_that!(unsafe { SimulationTimeController::<E, S>::remove_cfg(test.name(), test.config()) }.unwrap(), eq true);
    assert_that!(SimulationTimeController::<E, S>::list_cfg(test.config()).unwrap(), len 0);
    assert_that!(SimulationTimeController::<E, S>::does_exist_cfg(test.name(), test.config()).unwrap(), eq false);
}

#[test]
fn time_controller_can_be_created_once() {
    let test = TestFixture::new();
    let sut1 = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id());
    assert_that!(sut1, is_ok);

    let sut2 = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id());
    assert_that!(sut2, is_err);
    assert_that!(sut2.err().unwrap(), eq TimeControllerBuilderCreateError::AlreadyCreatedByAnotherInstance);
}

#[test]
fn open_time_controller_fails_when_not_created_before() {
    let name = generate_file_path().file_name();
    let config = create_time_controller_config();
    let owner_id =
        OwnerId::new((unique_system_id::UniqueSystemId::new().unwrap().value() >> 64) as u64)
            .unwrap();
    let sut = SimulationClockBuilder::<E, S>::new(&name)
        .config(&config)
        .open_time_controller(owner_id);
    assert_that!(sut, is_err);
    assert_that!(sut.err().unwrap(), eq TimeControllerBuilderOpenError::TimeControllerDoesNotExist);
}

#[test]
fn time_controller_can_be_opened_once() {
    let test = TestFixture::new();
    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();

    // add additional clock that opens the clock internals so that OSes like windows, that remove
    // all shm's when no process is using them, also pass the test
    let _clock = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_clock()
        .unwrap();

    drop(time_controller);

    let sut1 = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_time_controller(test.owner_id());
    assert_that!(sut1, is_ok);

    let sut2 = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_time_controller(test.owner_id());
    assert_that!(sut2, is_err);
    assert_that!(sut2.err().unwrap(), eq TimeControllerBuilderOpenError::AlreadyOpenedByAnotherInstance);
}

#[test]
fn open_or_create_time_controller_works_when_not_created_before() {
    let test = TestFixture::new();
    let sut1 = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_or_create_time_controller(test.owner_id());
    assert_that!(sut1, is_ok);

    let sut2 = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_or_create_time_controller(test.owner_id());
    assert_that!(sut2, is_err);
    assert_that!(sut2.err().unwrap(), eq TimeControllerBuilderOpenOrCreateError::AlreadyOpenedByAnotherInstance);
}

#[test]
fn open_or_create_time_controller_works_when_time_controller_was_dropped() {
    let test = TestFixture::new();
    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    drop(time_controller);

    let sut = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_or_create_time_controller(test.owner_id());
    assert_that!(sut, is_ok);
}

#[test]
fn advance_returns_old_timepoint() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(14873);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();

    let tp0 = time_controller.advance(duration).unwrap();
    assert_that!(tp0, eq TimePoint::new());
    let tp1 = time_controller.advance(2 * duration).unwrap();
    assert_that!(tp1, eq TimePoint::from_nanos(duration.as_nanos()));
    let tp2 = time_controller.advance(duration).unwrap();
    assert_that!(tp2, eq TimePoint::from_nanos(3 * duration.as_nanos()));
}

#[test]
fn open_clock_succeeds_when_time_controller_was_created_before() {
    let test = TestFixture::new();
    let _time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();

    assert_that!(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock(),
        is_ok
    );
}

#[test]
fn open_clock_succeeds_without_time_controller() {
    let test = TestFixture::new();

    assert_that!(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock(),
        is_ok
    );
}

#[test]
fn open_two_clocks_works() {
    let test = TestFixture::new();

    let _clock = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_clock()
        .unwrap();

    assert_that!(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock(),
        is_ok
    );
}

#[test]
fn time_controller_can_be_created_after_clock() {
    let test = TestFixture::new();

    let _clock = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_clock()
        .unwrap();

    assert_that!(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .create_time_controller(test.owner_id()),
        is_ok
    );
    assert_that!(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_or_create_time_controller(test.owner_id()),
        is_ok
    );
    assert_that!(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_time_controller(test.owner_id()),
        is_ok
    );
}

#[test]
fn now_returns_current_time() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(452381790);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_clock()
        .unwrap();

    assert_that!(clock.now().unwrap(), eq TimePoint::new());

    time_controller
        .advance(duration)
        .expect("advance time worked");
    assert_that!(clock.now().unwrap(), eq TimePoint::from_nanos(duration.as_nanos()));

    time_controller
        .advance(2 * duration)
        .expect("advance time worked");
    assert_that!(clock.now().unwrap(), eq TimePoint::from_nanos(3 * duration.as_nanos()));
}

#[test]
fn now_returns_current_time_with_configured_creation_time() {
    let name = generate_file_path().file_name();
    let tp = TimePoint::from_nanos(6253);
    let config = create_time_controller_config().creation_time(tp);
    let duration = Duration::from_nanos(452381790);
    let owner_id =
        OwnerId::new((unique_system_id::UniqueSystemId::new().unwrap().value() >> 64) as u64)
            .unwrap();

    let time_controller = SimulationClockBuilder::<E, S>::new(&name)
        .config(&config)
        .create_time_controller(owner_id)
        .unwrap();
    let clock = SimulationClockBuilder::<E, S>::new(&name)
        .config(&config)
        .open_clock()
        .unwrap();

    assert_that!(clock.now().unwrap(), eq tp);

    time_controller
        .advance(duration)
        .expect("advance time worked");
    assert_that!(clock.now().unwrap(), eq tp + duration);

    time_controller
        .advance(2 * duration)
        .expect("advance time worked");
    assert_that!(clock.now().unwrap(), eq tp + (3 * duration));

    cleanup_clock_state(&name, &config);
}

#[test]
fn schedule_on_returns_zero_duration_when_timeout_has_already_expired() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .event_config(test.event_config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .event_config(test.event_config())
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"foo") };
    let _listener = <E as Event>::ListenerBuilder::new(&listener_name)
        .config(test.event_config())
        .create(clock.clone())
        .unwrap();
    let timeout = Timeout::At(TimePoint::from_nanos(40));

    let _ = time_controller.advance(duration);

    let handle = clock.schedule_on(timeout, &listener_name);
    assert_that!(handle, is_ok);
    match handle.unwrap() {
        ScheduleOnHandle::TranslatedTimeout(t) => {
            assert_that!(t, eq Timeout::By(Duration::ZERO));
        }
        ScheduleOnHandle::Guard(_) => {
            assert_that!(shall_never_be_reached);
        }
    };
}

#[test]
fn schedule_on_returns_guard_when_timeout_has_not_expired() {
    let test = TestFixture::new();

    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"foo") };
    let timeout = Timeout::At(TimePoint::from_nanos(100));

    let handle = clock.schedule_on(timeout, &listener_name);
    assert_that!(handle, is_ok);
    if let ScheduleOnHandle::TranslatedTimeout(_) = handle.unwrap() {
        assert_that!(shall_never_be_reached);
    }
}

#[test]
fn advance_does_not_notify_when_timeout_was_scheduled_with_schedule_on() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .event_config(test.event_config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .event_config(test.event_config())
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"foo") };
    let listener = <E as Event>::ListenerBuilder::new(&listener_name)
        .config(test.event_config())
        .create(clock.clone())
        .unwrap();
    let timeout = Timeout::By(duration);
    let _handle = clock.schedule_on(timeout, &listener_name).unwrap();
    assert_that!(listener.try_wait(&mut |_| {}).unwrap(), eq 0);

    let _ = time_controller.advance(duration / 2);
    assert_that!(listener.try_wait(&mut |_| {}).unwrap(), eq 0);

    let _ = time_controller.advance(duration);
    assert_that!(listener.try_wait(&mut |_| {}).unwrap(), eq 0);
}

#[test]
fn guard_deregisters_timeout() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .event_config(test.event_config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .event_config(test.event_config())
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"foo") };
    let listener = <E as Event>::ListenerBuilder::new(&listener_name)
        .config(test.event_config())
        .create(clock.clone())
        .unwrap();
    let timeout = Timeout::By(duration);

    let handle = clock.schedule_on(timeout, &listener_name).unwrap();
    let guard = match handle {
        ScheduleOnHandle::TranslatedTimeout(_) => {
            assert_that!(shall_never_be_reached);
        }
        ScheduleOnHandle::Guard(g) => g,
    };

    drop(guard);

    let _ = time_controller.advance(2 * duration);
    assert_that!(listener.try_wait(&mut |_| {}).unwrap(), eq 0);
}

#[test]
fn schedule_returns_zero_timeout_when_passed_timeout_has_already_expired() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(100);
    let timeout = Timeout::At(TimePoint::from_nanos(50));

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock()
            .unwrap(),
    );

    let _ = time_controller.advance(duration);

    let handle = clock.schedule(timeout).unwrap();
    let t = match handle {
        ScheduleHandle::TranslatedTimeout(t) => t,
        ScheduleHandle::GuardAndListener(_) => {
            assert_that!(shall_never_be_reached);
        }
    };
    assert_that!(t, eq Timeout::By(Duration::ZERO));
}

#[test]
fn schedule_returns_guard_and_listener_when_timeout_has_not_expired() {
    let test = TestFixture::new();

    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock()
            .unwrap(),
    );

    let timeout = Timeout::At(TimePoint::from_nanos(100));

    let handle = clock.schedule(timeout);
    assert_that!(handle, is_ok);
    if let ScheduleHandle::TranslatedTimeout(_) = handle.unwrap() {
        assert_that!(shall_never_be_reached);
    }
}

#[test]
fn advance_wakes_when_timeout_was_scheduled_with_schedule() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(100);
    let timeout = Timeout::By(duration);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock()
            .unwrap(),
    );

    let handle = clock.schedule(timeout).unwrap();
    let (_guard, listener) = match handle {
        ScheduleHandle::GuardAndListener((g, l)) => (g, l),
        _ => {
            assert_that!(shall_never_be_reached);
        }
    };
    let reactor = iceoryx2_cal::reactor::posix_select::ReactorBuilder::new()
        .create(clock.clone())
        .unwrap();
    let _reactor_guard = reactor.attach(&*listener);

    assert_that!(reactor.try_wait(|_| {}).unwrap(), eq 0);

    let _ = time_controller.advance(duration / 2);
    assert_that!(reactor.try_wait(|_| {}).unwrap(), eq 0);

    let _ = time_controller.advance(duration);
    assert_that!(reactor.try_wait(|_| {}).unwrap(), eq 1);
}

#[test]
fn guard_deregisters_timeout_that_was_registered_with_schedule() {
    let test = TestFixture::new();
    let duration = Duration::from_nanos(100);
    let timeout = Timeout::By(duration);

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock()
            .unwrap(),
    );

    let handle = clock.schedule(timeout).unwrap();
    let (guard, listener) = match handle {
        ScheduleHandle::GuardAndListener((g, l)) => (g, l),
        _ => {
            assert_that!(shall_never_be_reached);
        }
    };
    let reactor = iceoryx2_cal::reactor::posix_select::ReactorBuilder::new()
        .create(clock.clone())
        .unwrap();
    let _reactor_guard = reactor.attach(&*listener);

    drop(guard);

    let _ = time_controller.advance(2 * duration);
    assert_that!(reactor.try_wait(|_| {}).unwrap(), eq 0);
}

#[test]
fn blocking_sleep_does_not_block_when_timeout_expired() {
    let test = TestFixture::new();
    let _watchdog = Watchdog::new();
    let duration = Duration::from_millis(1);
    let timeout = Timeout::At(TimePoint::from_nanos(100));

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_clock()
        .unwrap();

    let _ = time_controller.advance(duration);

    assert_that!(clock.blocking_sleep(timeout), is_ok);
}

#[test]
fn blocking_sleep_blocks_until_timeout_has_expired() {
    let test = TestFixture::new();
    let _watchdog = Watchdog::new();
    let duration = Duration::from_millis(12);
    let timeout = Timeout::At(TimePoint::from_millis(12));

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .open_clock()
        .unwrap();

    let start = clock.now().unwrap();
    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            let _ = time_controller.advance(duration / 3);
            let _ = time_controller.advance(duration / 3);
            let _ = time_controller.advance(duration / 3);
        })?;
        Ok(())
    })
    .unwrap();

    assert_that!(clock.blocking_sleep(timeout), is_ok);
    let end = clock.now().unwrap();
    assert_that!(end - start, time_at_least duration);
}

#[test]
fn schedule_capacity_cannot_be_exceeded() {
    let test = TestFixture::new();

    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"hui") };
    let timeout = Timeout::At(TimePoint::from_nanos(100));
    let mut handles = Vec::new();

    for _ in 0..DEFAULT_SCHEDULE_CAPACITY {
        handles.push(clock.schedule_on(timeout, &listener_name));
    }
    let handle = clock.schedule_on(timeout, &listener_name);
    assert_that!(handle, is_err);
    assert_that!(handle.err().unwrap(), eq ClockListenerScheduleError::ClockScheduleCapacityExceeded);

    drop(handles);

    let mut handles = Vec::new();
    for _ in 0..DEFAULT_SCHEDULE_CAPACITY {
        handles.push(clock.schedule(timeout));
    }
    let handle = clock.schedule(timeout);
    assert_that!(handle, is_err);
    assert_that!(handle.err().unwrap(), eq ClockReactorScheduleError::ClockScheduleCapacityExceeded);
}

#[test]
fn concurrent_time_controller_creation_succeeds_once() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let owner_id = test.owner_id();
    let _watchdog = Watchdog::new_with_timeout(Duration::from_secs(60));
    let number_of_threads = (SystemInfo::NumberOfCpuCores.value()).clamp(2, 16);
    const NUMBER_OF_ITERATIONS: usize = 25;
    let barrier_handle = BarrierHandle::new();
    let barrier = Arc::new(
        BarrierBuilder::new(2 * number_of_threads as u32)
            .create(&barrier_handle)
            .unwrap(),
    );
    let mutex_handle = MutexHandle::new();
    let time_controller_storage: Arc<Mutex<Option<SimulationTimeController<E, S>>>> = Arc::new(
        MutexBuilder::new()
            .create(
                Some(
                    SimulationClockBuilder::<E, S>::new(name)
                        .config(config)
                        .create_time_controller(test.owner_id())
                        .unwrap(),
                ),
                &mutex_handle,
            )
            .unwrap(),
    );
    let success_counter = Arc::new(AtomicU64::new(0));

    let _clock = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .open_clock()
        .unwrap();
    let mut s = time_controller_storage.lock().unwrap();
    *s = None;
    drop(s);

    thread_scope(|s| {
        for _ in 0..number_of_threads {
            let storage = time_controller_storage.clone();
            let b = barrier.clone();
            let counter = success_counter.clone();
            s.thread_builder().spawn(move || {
                b.wait();
                for _ in 0..NUMBER_OF_ITERATIONS {
                    match SimulationClockBuilder::<E, S>::new(name)
                        .config(config)
                        .create_time_controller(owner_id)
                    {
                        Ok(time_controller) => {
                            counter.fetch_add(1, Ordering::Relaxed);
                            let mut s = storage.lock().unwrap();
                            assert_that!((*s).replace(time_controller), is_none);
                        }
                        Err(e) => {
                            assert_that!(e, eq TimeControllerBuilderCreateError::AlreadyCreatedByAnotherInstance);
                        }
                    }
                }
            })?;
        }
        for _ in 0..number_of_threads {
            let storage = time_controller_storage.clone();
            let b = barrier.clone();
            let counter = success_counter.clone();
            s.thread_builder().spawn(move || {
                b.wait();
                for _ in 0..NUMBER_OF_ITERATIONS {
                    match SimulationClockBuilder::<E, S>::new(name)
                        .config(config)
                        .open_or_create_time_controller(owner_id)
                    {
                        Ok(time_controller) => {
                            counter.fetch_add(1, Ordering::Relaxed);
                            let mut s = storage.lock().unwrap();
                            assert_that!((*s).replace(time_controller), is_none);
                        }
                        Err(e) => {
                            assert_that!((e == TimeControllerBuilderOpenOrCreateError::AlreadyOpenedByAnotherInstance) ||
                                (e == TimeControllerBuilderOpenOrCreateError::ClockStateNotInitialized), eq true);
                        }
                    }
                }
            })?;
        }
        Ok(())
    })
    .unwrap();

    assert_that!(success_counter.load(Ordering::Relaxed), eq 1);
    assert_that!(time_controller_storage.lock().unwrap(), is_some);
}

#[test]
fn concurrent_time_controller_opening_succeeds_once() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let _watchdog = Watchdog::new();
    let number_of_threads = (SystemInfo::NumberOfCpuCores.value()).clamp(2, 16);
    const NUMBER_OF_ITERATIONS: usize = 25;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(number_of_threads as u32)
        .create(&barrier_handle)
        .unwrap();
    let mutex_handle = MutexHandle::new();
    let time_controller_storage: Arc<Mutex<Option<SimulationTimeController<E, S>>>> =
        Arc::new(MutexBuilder::new().create(None, &mutex_handle).unwrap());
    let success_counter = AtomicU64::new(0);

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let _clock = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .open_clock()
        .unwrap();
    drop(time_controller);

    thread_scope(|s| {
        for _ in 0..number_of_threads {
            s.thread_builder().spawn(|| {
                barrier.wait();
                for _ in 0..NUMBER_OF_ITERATIONS {
                    let storage = time_controller_storage.clone();
                    if let Ok(time_controller) = SimulationClockBuilder::<E, S>::new(name)
                        .config(config)
                        .open_time_controller(test.owner_id())
                    {
                        success_counter.fetch_add(1, Ordering::Relaxed);
                        let mut s = storage.lock().unwrap();
                        assert_that!((*s).replace(time_controller), is_none);
                    }
                }
            })?;
        }
        Ok(())
    })
    .unwrap();

    assert_that!(success_counter.load(Ordering::Relaxed), eq 1);
    assert_that!(time_controller_storage.lock().unwrap(), is_some);
}

#[test]
fn open_clock_concurrently_always_succeeds_when_clock_storage_exists() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let _watchdog = Watchdog::new();
    let number_of_threads = (SystemInfo::NumberOfCpuCores.value()).clamp(2, 16);
    const NUMBER_OF_ITERATIONS: usize = 25;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(number_of_threads as u32)
        .create(&barrier_handle)
        .unwrap();
    let clock = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .open_clock();
    assert_that!(clock, is_ok);

    thread_scope(|s| {
        for _ in 0..number_of_threads {
            s.thread_builder().spawn(|| {
                barrier.wait();
                for _ in 0..NUMBER_OF_ITERATIONS {
                    assert_that!(
                        SimulationClockBuilder::<E, S>::new(name)
                            .config(config)
                            .open_clock(),
                        is_ok
                    );
                }
            })?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn now_returns_correct_timepoint_when_time_is_advanced_concurrently() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let _watchdog = Watchdog::new();
    const NUMBER_OF_ITERATIONS: usize = 250;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();
    const DURATION: Duration = Duration::from_millis(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .open_clock()
        .unwrap();

    let keep_running = AtomicBool::new(true);

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            while keep_running.load(Ordering::Relaxed) {
                time_controller
                    .advance(DURATION)
                    .expect("advance time succeeds");
            }
        })?;
        s.thread_builder().spawn(|| {
            let mut old_time = TimePoint::new();
            barrier.wait();
            for _ in 0..NUMBER_OF_ITERATIONS {
                let current_time = clock.now().unwrap();
                let diff = (current_time - old_time).as_millis() as u128;
                if diff > 0 {
                    assert_that!(diff % DURATION.as_millis(), eq 0);
                    old_time = current_time;
                }
            }
            keep_running.store(false, Ordering::Relaxed);
        })?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn schedule_on_succeeds_when_time_is_advanced_concurrently() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let event_config = test.event_config();
    let _watchdog = Watchdog::new();
    const NUMBER_OF_ITERATIONS: u128 = 10;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();
    const DURATION: Duration = Duration::from_millis(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .event_config(event_config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(name)
            .config(config)
            .event_config(event_config)
            .open_clock()
            .unwrap(),
    );

    let keep_running = AtomicBool::new(true);
    let listener_name = unsafe { FileName::new_unchecked_const(b"Picard") };
    let listener = <E as Event>::ListenerBuilder::new(&listener_name)
        .config(event_config)
        .create(clock.clone())
        .unwrap();

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            while keep_running.load(Ordering::Relaxed) {
                time_controller
                    .advance(DURATION)
                    .expect("advance time succeeds");
            }
        })?;

        s.thread_builder().spawn(|| {
            barrier.wait();
            for i in 0..NUMBER_OF_ITERATIONS {
                let timeout =
                    Timeout::At(TimePoint::from_millis((i + 1) * 4 * DURATION.as_millis()));
                let handle = clock.schedule_on(timeout, &listener_name);
                assert_that!(handle, is_ok);
                match handle.unwrap() {
                    ScheduleOnHandle::Guard(_g) => {
                        assert_that!(listener.blocking_wait(&mut |_| {}).unwrap(), eq 0);
                    }
                    ScheduleOnHandle::TranslatedTimeout(_) => {
                        assert_that!(listener.blocking_wait(&mut |_| {}).unwrap(), eq 0);
                    }
                }
            }
            keep_running.store(false, Ordering::Relaxed);
        })?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn schedule_succeeds_when_time_is_advanced_concurrently() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let _watchdog = Watchdog::new();
    const NUMBER_OF_ITERATIONS: u128 = 10;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();
    const DURATION: Duration = Duration::from_millis(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(name)
            .config(config)
            .open_clock()
            .unwrap(),
    );

    let keep_running = AtomicBool::new(true);
    let sleep_duration = Duration::from_micros(100);

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            while keep_running.load(Ordering::Relaxed) {
                time_controller
                    .advance(DURATION)
                    .expect("advance time succeeds");
                nanosleep(sleep_duration).unwrap();
            }
        })?;

        s.thread_builder().spawn(|| {
            let reactor = iceoryx2_cal::reactor::posix_select::ReactorBuilder::new()
                .create(clock.clone())
                .unwrap();
            barrier.wait();
            for i in 0..NUMBER_OF_ITERATIONS {
                let timeout =
                    Timeout::At(TimePoint::from_millis((i + 1) * 4 * DURATION.as_millis()));
                let handle = clock.schedule(timeout);
                assert_that!(handle, is_ok);
                match handle.unwrap() {
                    ScheduleHandle::GuardAndListener((_g, l)) => {
                        let _reactor_guard = reactor.attach(&*l);
                        assert_that!(reactor.blocking_wait(|_| {}).unwrap(), eq 1);
                    }
                    ScheduleHandle::TranslatedTimeout(_) => {}
                }
            }
            keep_running.store(false, Ordering::Relaxed);
        })?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn blocking_sleep_is_unblocked_when_time_is_advanced_concurrently() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let _watchdog = Watchdog::new();
    let number_of_threads = (SystemInfo::NumberOfCpuCores.value()).clamp(2, 16) as u32;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(1 + number_of_threads)
        .create(&barrier_handle)
        .unwrap();
    const DURATION: Duration = Duration::from_millis(100);

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(name)
            .config(config)
            .open_clock()
            .unwrap(),
    );

    let keep_running = AtomicBool::new(true);
    let finished_threads = AtomicU32::new(0);
    let timeout = Timeout::At(TimePoint::from_millis(DURATION.as_millis() * 10));
    let sleep_duration = Duration::from_micros(100);

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            while finished_threads.load(Ordering::Relaxed) != number_of_threads {
                time_controller
                    .advance(DURATION)
                    .expect("advance time succeeds");
                nanosleep(sleep_duration).unwrap();
            }
        })?;

        for _ in 0..number_of_threads {
            s.thread_builder().spawn(|| {
                barrier.wait();
                assert_that!(clock.blocking_sleep(timeout), is_ok);
                finished_threads.fetch_add(1, Ordering::Relaxed);
            })?;
            keep_running.store(false, Ordering::Relaxed);
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn schedule_different_timeouts_concurrently_works() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let event_config = test.event_config();
    let _watchdog = Watchdog::new();
    const NUMBER_OF_ITERATIONS: u64 = 25;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .event_config(event_config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(name)
            .config(config)
            .event_config(event_config)
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"Make It So!") };
    let _listener = <E as Event>::ListenerBuilder::new(&listener_name)
        .config(event_config)
        .create(clock.clone())
        .unwrap();

    time_controller
        .advance(Duration::from_millis(100))
        .expect("advance time succeeds");

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            for i in 0..NUMBER_OF_ITERATIONS {
                let timeout = Timeout::At(TimePoint::from_secs(i));
                assert_that!(clock.schedule_on(timeout, &listener_name), is_ok);
            }
        })?;

        s.thread_builder().spawn(|| {
            barrier.wait();
            for i in 0..NUMBER_OF_ITERATIONS {
                let timeout = Timeout::At(TimePoint::from_secs(i));
                assert_that!(clock.schedule(timeout), is_ok);
            }
        })?;

        Ok(())
    })
    .unwrap();
}

#[test]
fn schedule_same_timeouts_concurrently_works() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let event_config = test.event_config();
    let _watchdog = Watchdog::new();
    const NUMBER_OF_ITERATIONS: u64 = 25;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .event_config(event_config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(name)
            .config(config)
            .event_config(event_config)
            .open_clock()
            .unwrap(),
    );

    let listener_name = unsafe { FileName::new_unchecked_const(b"Chekov") };
    let _listener = <E as Event>::ListenerBuilder::new(&listener_name)
        .config(event_config)
        .create(clock.clone())
        .unwrap();
    let timeout = Timeout::At(TimePoint::new());

    time_controller
        .advance(Duration::from_millis(100))
        .expect("advance time succeeds");

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            for _ in 0..NUMBER_OF_ITERATIONS {
                assert_that!(clock.schedule_on(timeout, &listener_name), is_ok);
            }
        })?;

        s.thread_builder().spawn(|| {
            barrier.wait();
            for _ in 0..NUMBER_OF_ITERATIONS {
                assert_that!(clock.schedule(timeout), is_ok);
            }
        })?;

        Ok(())
    })
    .unwrap();
}

#[test]
fn listener_only_wakes_up_when_advance_is_called() {
    let test = TestFixture::new();
    let _watchdog = Watchdog::new();
    let duration = Duration::from_millis(10);
    let timeout = Duration::from_millis(32);
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();

    let time_controller = SimulationClockBuilder::<E, S>::new(test.name())
        .config(test.config())
        .event_config(test.event_config())
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(test.name())
            .config(test.config())
            .event_config(test.event_config())
            .open_clock()
            .unwrap(),
    );

    let listener = <E as Event>::ListenerBuilder::new(test.name())
        .config(test.event_config())
        .create(clock)
        .unwrap();

    let mut old_timepoint = TimePoint::new();
    let keep_running = AtomicBool::new(true);
    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            while keep_running.load(Ordering::SeqCst) {
                old_timepoint = time_controller
                    .advance(duration)
                    .expect("advance time succeeds");
            }
        })?;

        s.thread_builder().spawn(|| {
            barrier.wait();
            listener.timed_wait(&mut |_| {}, timeout).unwrap();
            keep_running.store(false, Ordering::SeqCst);
        })?;

        Ok(())
    })
    .unwrap();

    assert_that!(old_timepoint, ge TimePoint::new() + 3 * duration);
}

#[test]
fn reactor_is_not_notified_when_timeout_is_expired() {
    let test = TestFixture::new();
    let name = test.name();
    let config = test.config();
    let event_config = test.event_config();
    let _watchdog = Watchdog::new();
    const NUMBER_OF_ITERATIONS: u128 = 10;
    let barrier_handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();

    let time_controller = SimulationClockBuilder::<E, S>::new(name)
        .config(config)
        .event_config(event_config)
        .create_time_controller(test.owner_id())
        .unwrap();
    let clock = Arc::new(
        SimulationClockBuilder::<E, S>::new(name)
            .config(config)
            .event_config(event_config)
            .open_clock()
            .unwrap(),
    );

    let keep_running = AtomicBool::new(true);
    let duration: Duration = Duration::from_millis(10);
    let sleep_duration = Duration::from_millis(10);
    let timeout = duration * 10;

    thread_scope(|s| {
        s.thread_builder().spawn(|| {
            barrier.wait();
            while keep_running.load(Ordering::Relaxed) {
                time_controller
                    .advance(duration)
                    .expect("advance time succeeds");
                nanosleep(sleep_duration).unwrap();
            }
        })?;

        s.thread_builder().spawn(|| {
            let reactor = iceoryx2_cal::reactor::posix_select::ReactorBuilder::new()
                .create(clock.clone())
                .unwrap();
            let listener = <E as Event>::ListenerBuilder::new(test.name())
                .config(event_config)
                .create(clock)
                .unwrap();
            let notifier = <E as Event>::NotifierBuilder::new(name)
                .config(event_config)
                .open()
                .unwrap();
            let _guard = reactor.attach(&listener);
            barrier.wait();

            for _ in 0..NUMBER_OF_ITERATIONS {
                // notify so that timed_wait() returns 1
                notifier.notify(EventId::new(0)).unwrap();
                assert_that!(reactor.timed_wait(|_| {}, timeout), eq Ok(1));

                // consume data so that next timed_wait() call blocks until timeout is reached
                // and returns 0 (wake_up)
                listener.try_wait(&mut |_| {}).unwrap();
                assert_that!(reactor.timed_wait(|_| {}, timeout), eq Ok(0));

                // notify so that timed_wait() returns 1 again
                notifier.notify(EventId::new(0)).unwrap();
                assert_that!(reactor.timed_wait(|_| {}, timeout), eq Ok(1));
            }
            keep_running.store(false, Ordering::Relaxed);
        })?;
        Ok(())
    })
    .unwrap();
}
