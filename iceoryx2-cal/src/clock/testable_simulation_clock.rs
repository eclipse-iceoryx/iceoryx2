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

use alloc::boxed::Box;
use core::{fmt::Debug, ptr::NonNull, time::Duration};
use iceoryx2_bb_concurrency::lazy_lock::LazyLock;
use iceoryx2_bb_system_types::path::Path;

use iceoryx2_bb_concurrency::atomic::{AtomicBool, Ordering};
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_lock_free::mpmc::container::OwnerId;
use iceoryx2_bb_posix::{
    clock::nanosleep,
    file_descriptor_set::SynchronousMultiplexing,
    mutex::{Handle, Mutex, MutexBuilder, MutexHandle},
    thread::{ThreadBuilder, ThreadName},
};
use iceoryx2_bb_si_units::TimePoint;
use iceoryx2_bb_system_types::file_name::FileName;
use iceoryx2_log::{fail, fatal_panic};

use crate::{
    alloc::string::{String, ToString},
    clock::simulation_clock::SimulationClockState,
    event::NamedConceptMgmt,
    named_concept::NamedConceptConfiguration,
};
use crate::{
    clock::{
        Clock, ClockBlockingSleepError, ClockBuilder, ClockBuilderOpenClockError,
        ClockListenerSchedule, ClockNow, ClockReactorSchedule, SteppedClock, TimeController,
        TimeControllerBuilder, Timeout,
        simulation_clock::{SimulationClock, SimulationClockBuilder, TimeControllerConfig},
    },
    dynamic_storage::DynamicStorageFamily,
    event::Event,
};

#[derive(Debug)]
pub struct TestableSimulationClock<E: Event, S: DynamicStorageFamily + Debug> {
    clock: SimulationClock<E, S>,
}

impl<E: Event, S: DynamicStorageFamily + Debug> SteppedClock for TestableSimulationClock<E, S> {}

impl<E: Event, S: DynamicStorageFamily + Debug> Abandonable for TestableSimulationClock<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        unsafe {
            <SimulationClock<E, S> as Abandonable>::abandon_in_place(NonNull::from_mut(
                &mut this.clock,
            ));
        }
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> ClockListenerSchedule
    for TestableSimulationClock<E, S>
{
    fn schedule_on<'a>(
        &'a self,
        timeout: Timeout,
        listener_name: &FileName,
    ) -> Result<super::ScheduleOnHandle<'a>, super::ClockListenerScheduleError> {
        self.clock.schedule_on(timeout, listener_name)
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> ClockNow for TestableSimulationClock<E, S> {
    fn now(&self) -> Result<TimePoint, super::ClockNowError> {
        self.clock.now()
    }
}

impl<E: Event + 'static, S: DynamicStorageFamily + Debug> ClockReactorSchedule
    for TestableSimulationClock<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    fn schedule<'a>(
        &'a self,
        timeout: Timeout,
    ) -> Result<super::ScheduleHandle<'a>, super::ClockReactorScheduleError> {
        self.clock.schedule(timeout)
    }
}

impl<E: Event + 'static, S: DynamicStorageFamily + Debug> Clock<E> for TestableSimulationClock<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    type Configuration = TimeControllerConfig<S>;
    type Builder = TestableSimulationClockBuilder<E, S>;
    const HAS_TIME_CONTROLLER_SUPPORT: bool = true;

    fn blocking_sleep(&self, timeout: Timeout) -> Result<(), ClockBlockingSleepError> {
        self.clock.blocking_sleep(timeout)
    }
}

#[derive(Debug)]
pub struct TestableSimulationClockBuilder<E: Event, S: DynamicStorageFamily + Debug> {
    builder: SimulationClockBuilder<E, S>,
    name: FileName,
    config: TimeControllerConfig<S>,
    event_config: E::Configuration,
}

impl<E: Event + 'static, S: DynamicStorageFamily + Debug>
    ClockBuilder<E, TestableSimulationClock<E, S>> for TestableSimulationClockBuilder<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    fn new(name: &FileName) -> Self {
        Self {
            builder: SimulationClockBuilder::new(name).timeout(Duration::from_secs(1)),
            name: *name,
            config: TimeControllerConfig::default(),
            event_config: E::Configuration::default(),
        }
    }
    fn config(mut self, config: &TimeControllerConfig<S>) -> Self {
        self.builder = self.builder.config(config);
        self.config = config.clone();
        self
    }

    fn event_config(mut self, config: &<E>::Configuration) -> Self {
        self.builder = self.builder.event_config(config);
        self.event_config = config.clone();
        self
    }

    fn open_clock(self) -> Result<TestableSimulationClock<E, S>, ClockBuilderOpenClockError> {
        static IS_TIME_CONTROLLER_THREAD_STARTED: AtomicBool = AtomicBool::new(false);
        static CONFIG_STATE_MTX_HANDLE: LazyLock<MutexHandle<ConfigState>> =
            LazyLock::new(MutexHandle::new);
        static CONFIG_STATE: LazyLock<Mutex<'static, 'static, ConfigState>> = LazyLock::new(|| {
            fatal_panic!(from "TestableSimulationClock::open_clock()",
                when MutexBuilder::new()
                    .is_interprocess_capable(false)
                    .create(ConfigState::new(), &CONFIG_STATE_MTX_HANDLE),
                "Failed to create config state.")
        });

        // we create a config lock guard here and hold on to it, to entangle high concurrency
        // opening of dynamic storages that lead, for whatever reason, on windows to a stack overflow
        let mut config_guard = CONFIG_STATE.lock().unwrap();
        IS_TIME_CONTROLLER_THREAD_STARTED
            .store(config_guard.is_type_compatible::<S, E>(), Ordering::Relaxed);
        config_guard.update::<S, E>(&self.name, &self.config, &self.event_config);

        let clock = self
            .builder
            .config(&self.config)
            .event_config(&self.event_config)
            .open_clock();
        match clock {
            Ok(clock) => {
                if let Ok(false) = IS_TIME_CONTROLLER_THREAD_STARTED.compare_exchange(
                    false,
                    true,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                ) {
                    // create background thread for time controller
                    static TIME_CONTROLLER_THREAD: TimeControllerThread =
                        TimeControllerThread::new();
                    let time_controller_thread = Box::new(
                        ThreadBuilder::new()
                            .name(
                                &ThreadName::from_bytes(b"time_controller")
                                    .expect("valid thread name"),
                            )
                            .spawn(|| {
                                let mut current_config_generation = 0;
                                let mut current_config = CONFIG_STATE.lock().unwrap().clone();
                                let duration = Duration::from_millis(10);
                                let mut time_controller = None;

                                while TIME_CONTROLLER_THREAD.keep_running.load(Ordering::SeqCst) {

                                    // we create a config lock guard here and hold on to it, to entangle high concurrency
                                    // opening of dynamic storages that lead, for whatever reason, on windows to a stack overflow
                                    let config_guard = CONFIG_STATE.lock().unwrap();
                                    // The time controller thread may run for several tests, but clocks will
                                    // be newly created with every new test. We need to check if the configuration
                                    // have changed; otherwise the clock and the time controller work on
                                    // different clock states.
                                    if current_config_generation
                                        != config_guard.generation_counter()
                                    {
                                        if !config_guard.is_type_compatible::<S,E>() {
                                            break;
                                        }

                                        let old_storage_config =
                                            <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default()
                                                .prefix(&current_config.time_controller_prefix)
                                                .suffix(&current_config.time_controller_suffix)
                                                .path_hint(&current_config.time_controller_path_hint);
                                        let old_name = current_config.name;

                                        let config = config_guard.clone();
                                        let time_controller_config =
                                            TimeControllerConfig::<S>::default()
                                                .prefix(&config.time_controller_prefix)
                                                .suffix(&config.time_controller_suffix)
                                                .path_hint(&config.time_controller_path_hint);
                                        let event_config = E::Configuration::default()
                                            .prefix(&config.event_prefix)
                                            .suffix(&config.event_suffix)
                                            .path_hint(&config.event_path_hint);

                                        time_controller = Some(
                                            SimulationClockBuilder::<E, S>::new(&config.name)
                                                .config(&time_controller_config)
                                                .event_config(&event_config)
                                                .timeout(Duration::from_secs(1))
                                                .open_or_create_time_controller(OwnerId::EMPTY)
                                                .expect("time controller created"),
                                        );

                                        if current_config_generation != 0 {
                                            // clean up time controller resource
                                            unsafe {
                                                <S::Storage<SimulationClockState> as NamedConceptMgmt>::remove_cfg(&old_name, &old_storage_config)
                                                    .unwrap();
                                            }
                                        }

                                        current_config_generation = config.generation_counter;
                                        current_config = config;
                                    }
                                    drop(config_guard);

                                    nanosleep(duration).expect("successful nanosleep");
                                    if let Some(t) = &time_controller {
                                        t.advance(duration).expect("successful time advancement");
                                    }
                                }
                                IS_TIME_CONTROLLER_THREAD_STARTED.store(false, Ordering::SeqCst);
                                // clean up time controller resource
                                let old_storage_config =
                                    <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default()
                                        .prefix(&current_config.time_controller_prefix)
                                        .suffix(&current_config.time_controller_suffix)
                                        .path_hint(&current_config.time_controller_path_hint);
                                let old_name = current_config.name;
                                unsafe {
                                    <S::Storage<SimulationClockState> as NamedConceptMgmt>::remove_cfg(&old_name, &old_storage_config)
                                        .unwrap();
                                }
                            })
                            .expect("successful time controller thread creation"),
                    );
                    Box::leak(time_controller_thread);
                }
                Ok(TestableSimulationClock { clock })
            }
            Err(e) => {
                fail!(from "TestableSimulationClock::open_clock()", with e,
                    "The clock could not be opened due to {e:?}");
            }
        }
    }
}

#[derive(Clone, Debug)]
struct ConfigState {
    name: FileName,
    event_prefix: FileName,
    event_suffix: FileName,
    event_path_hint: Path,
    time_controller_prefix: FileName,
    time_controller_suffix: FileName,
    time_controller_path_hint: Path,
    storage_type: String,
    event_type: String,
    generation_counter: u64,
}

impl ConfigState {
    const fn new() -> Self {
        Self {
            name: unsafe { FileName::new_unchecked_const(b"none") },
            event_prefix: unsafe { FileName::new_unchecked_const(b"none") },
            event_suffix: unsafe { FileName::new_unchecked_const(b"none") },
            event_path_hint: unsafe { Path::new_unchecked_const(b"none") },
            time_controller_prefix: unsafe { FileName::new_unchecked_const(b"none") },
            time_controller_suffix: unsafe { FileName::new_unchecked_const(b"none") },
            time_controller_path_hint: unsafe { Path::new_unchecked_const(b"none") },
            storage_type: String::new(),
            event_type: String::new(),
            generation_counter: 0,
        }
    }

    fn update<S: DynamicStorageFamily + Debug, E: Event>(
        &mut self,
        name: &FileName,
        time_controller_config: &TimeControllerConfig<S>,
        event_config: &E::Configuration,
    ) {
        let mut old_counter = self.generation_counter;
        let new_prefix = time_controller_config.get_prefix();
        if self.time_controller_prefix != *new_prefix {
            self.time_controller_prefix = *new_prefix;
            old_counter += 1;
        }

        if self.name != *name {
            self.name = *name;
            old_counter += 1;
        }

        let new_suffix = time_controller_config.get_suffix();
        if self.time_controller_suffix != *new_suffix {
            self.time_controller_suffix = *new_suffix;
            old_counter += 1;
        }

        let new_path_hint = time_controller_config.get_path_hint();
        if self.time_controller_path_hint != *new_path_hint {
            self.time_controller_path_hint = *new_path_hint;
            old_counter += 1;
        }

        let new_prefix = event_config.get_prefix();
        if self.event_prefix != *new_prefix {
            self.event_prefix = *new_prefix;
            old_counter += 1;
        }

        let new_suffix = event_config.get_suffix();
        if self.event_suffix != *new_suffix {
            self.event_suffix = *new_suffix;
            old_counter += 1;
        }

        let new_path_hint = event_config.get_path_hint();
        if self.event_path_hint != *new_path_hint {
            self.event_path_hint = *new_path_hint;
            old_counter += 1;
        }

        let new_event_type = core::any::type_name::<E>();
        if self.event_type != new_event_type {
            self.event_type = new_event_type.to_string();
            old_counter += 1;
        }

        let new_storage_type = core::any::type_name::<S>();
        if self.storage_type != new_storage_type {
            self.storage_type = new_storage_type.to_string();
            old_counter += 1;
        }

        if old_counter != self.generation_counter {
            self.generation_counter += 1;
        }
    }

    fn is_type_compatible<S: DynamicStorageFamily + Debug, E: Event>(&self) -> bool {
        core::any::type_name::<S>() == self.storage_type
            && core::any::type_name::<E>() == self.event_type
    }

    fn generation_counter(&self) -> u64 {
        self.generation_counter
    }
}

struct TimeControllerThread {
    keep_running: AtomicBool,
}

impl TimeControllerThread {
    const fn new() -> Self {
        Self {
            keep_running: AtomicBool::new(true),
        }
    }
}

impl Drop for TimeControllerThread {
    fn drop(&mut self) {
        self.keep_running.store(false, Ordering::SeqCst);
    }
}
