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

use core::{fmt::Debug, ptr::NonNull, time::Duration};

use iceoryx2_bb_concurrency::atomic::{AtomicBool, Ordering};
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_lock_free::mpmc::container::OwnerId;
use iceoryx2_bb_posix::{
    clock::nanosleep,
    file::AccessMode,
    file_descriptor_set::SynchronousMultiplexing,
    thread::{Thread, ThreadBuilder, ThreadName},
};
use iceoryx2_bb_system_types::file_name::FileName;
use iceoryx2_log::fail;

use crate::{
    clock::{
        Clock, ClockBlockingSleepError, ClockBuilder, ClockBuilderOpenClockError,
        ClockListenerSchedule, ClockNow, ClockReactorSchedule, SteppedClock, TimeController,
        TimeControllerBuilder, Timeout,
        simulation_clock::{
            SimulationClock, SimulationClockBuilder, SimulationClockState, TimeControllerConfig,
        },
    },
    dynamic_storage::{DynamicStorage, DynamicStorageBuilder, DynamicStorageFamily},
    event::Event,
    named_concept::NamedConceptBuilder,
};

static ACTIVE: AtomicBool = AtomicBool::new(true);

#[derive(Debug)]
pub struct TestableSimulationClock<E: Event, S: DynamicStorageFamily + Debug> {
    clock: SimulationClock<E, S>,
    time_controller_owner: AtomicBool,
    name: FileName,
    config: TimeControllerConfig<S>,
    _time_controller_thread: Option<Thread>,
}

impl<E: Event, S: DynamicStorageFamily + Debug> SteppedClock for TestableSimulationClock<E, S> {}
unsafe impl<E: Event, S: DynamicStorageFamily + Debug> Send for TestableSimulationClock<E, S> {}
unsafe impl<E: Event, S: DynamicStorageFamily + Debug> Sync for TestableSimulationClock<E, S> {}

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

impl<E: Event, S: DynamicStorageFamily + Debug> Drop for TestableSimulationClock<E, S> {
    fn drop(&mut self) {
        if self.time_controller_owner.load(Ordering::SeqCst) {
            ACTIVE.store(false, Ordering::SeqCst);

            // clean up clock state
            if let Ok(s) =
                <<S as DynamicStorageFamily>::Storage<SimulationClockState> as DynamicStorage<
                    SimulationClockState,
                >>::Builder::new(&self.name)
                .config(self.config.get_storage_config())
                .open(AccessMode::ReadWrite)
            {
                s.acquire_ownership();
            }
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
    fn now(&self) -> Result<iceoryx2_bb_si_units::TimePoint, super::ClockNowError> {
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
        let clock = self
            .builder
            .config(&self.config)
            .event_config(&self.event_config)
            .open_clock();
        match clock {
            Ok(clock) => {
                let time_controller = SimulationClockBuilder::<E, S>::new(&self.name)
                    .config(&self.config)
                    .event_config(&self.event_config)
                    .open_or_create_time_controller(OwnerId::EMPTY);
                match time_controller {
                    Ok(tc) => Ok(TestableSimulationClock {
                        clock,
                        time_controller_owner: AtomicBool::new(true),
                        name: self.name,
                        config: self.config.clone(),
                        _time_controller_thread: Some(
                            ThreadBuilder::new()
                                .name(
                                    &ThreadName::from_bytes(b"time_controller")
                                        .expect("valid tread name"),
                                )
                                .spawn(move || {
                                    // TODO: duration from config? config = TimeControllerConfig + duration
                                    let duration = Duration::from_millis(10);
                                    while ACTIVE.load(Ordering::SeqCst) {
                                        nanosleep(duration).expect("successful nanosleep");
                                        tc.advance(duration).expect("successful time advancement");
                                    }
                                })
                                .expect("successful time controller thread creation"),
                        ),
                    }),
                    Err(_) => Ok(TestableSimulationClock {
                        clock,
                        time_controller_owner: AtomicBool::new(false),
                        name: self.name,
                        config: self.config.clone(),
                        _time_controller_thread: None,
                    }),
                }
            }
            Err(e) => {
                fail!(from "TestableSimulationClock::open_clock()", with e,
                    "The clock could not be opened due to {e:?}");
            }
        }
    }
}
