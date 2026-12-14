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

use core::fmt::Debug;

use crate::{
    clock::{
        Clock, ClockBlockingSleepError, ClockBuilder, ClockBuilderOpenClockError,
        ClockListenerSchedule, ClockListenerScheduleError, ClockNow, ClockNowError,
        ClockReactorSchedule, ClockReactorScheduleError, ScheduleGuard, ScheduleHandle,
        ScheduleOnHandle, SteppedClock, TimeController, TimeControllerAdvanceError,
        TimeControllerBuilder, TimeControllerBuilderCreateError, TimeControllerBuilderOpenError,
        TimeControllerBuilderOpenOrCreateError, Timeout,
        internal::{create_notifier, create_reactor_attachment, create_waiter},
    },
    dynamic_storage::{
        DynamicStorage, DynamicStorageBuilder, DynamicStorageCreateError, DynamicStorageFamily,
        DynamicStorageOpenError, DynamicStorageOpenOrCreateError,
    },
    event::{Event, ListenerWaitError, Notifier, UnixDatagramShmCountingBitSet},
    named_concept::{NamedConceptBuilder, NamedConceptConfiguration, NamedConceptMgmt},
};
use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;
use core::{marker::PhantomData, mem::MaybeUninit, ptr::NonNull, time::Duration};
use iceoryx2_bb_concurrency::atomic::{AtomicU64, Ordering};
use iceoryx2_bb_container::{
    byte_atomic::RelocatableByteAtomic,
    queue::RelocatableContainer,
    vector::{RelocatableVec, Vector},
};
use iceoryx2_bb_derive_macros::{AtomicCopy, ZeroCopySend};
use iceoryx2_bb_elementary_traits::{
    atomic_copy::AtomicCopy, testing::abandonable::Abandonable, zero_copy_send::ZeroCopySend,
};
use iceoryx2_bb_lock_free::mpmc::{
    robust_unique_index_set::OwnerId, unique_index_set::UniqueIndexSet,
    unique_index_set_enums::ReleaseMode,
};
use iceoryx2_bb_memory::bump_allocator::BumpAllocator;
use iceoryx2_bb_posix::{file::AccessMode, file_descriptor_set::SynchronousMultiplexing};
use iceoryx2_bb_si_units::TimePoint;
use iceoryx2_bb_system_types::{file_name::FileName, path::Path};
use iceoryx2_log::{debug, fail};

pub const DEFAULT_SCHEDULE_CAPACITY: usize = 100;

pub struct Guard<'a> {
    generation_counter: u64,
    index: u32,
    generation_counters: &'a RelocatableVec<AtomicU64>,
    index_list: &'a UniqueIndexSet,
}

impl<'a> ScheduleGuard<'a> for Guard<'a> {}

impl<'a> Drop for Guard<'a> {
    fn drop(&mut self) {
        if self.generation_counters[self.index as usize]
            .compare_exchange(
                self.generation_counter,
                0,
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_ok()
        {
            unsafe {
                self.index_list
                    .release_raw_index(self.index, ReleaseMode::Default)
            };
        }
    }
}

#[derive(Debug)]
pub struct TimeControllerConfig<S: DynamicStorageFamily + Debug> {
    storage_config: <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration,
    capacity: usize,
    creation_time: TimePoint,
}

impl<S: DynamicStorageFamily + Debug> Clone for TimeControllerConfig<S> {
    fn clone(&self) -> Self {
        Self {
            storage_config: self.storage_config.clone(),
            capacity: self.capacity,
            creation_time: self.creation_time,
        }
    }
}

impl<S: DynamicStorageFamily + Debug> Default for TimeControllerConfig<S> {
    fn default() -> Self {
        let storage_config =
            <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default();
        let storage_config = storage_config
            .suffix(&SimulationClock::<UnixDatagramShmCountingBitSet, S>::default_suffix());
        Self {
            storage_config,
            capacity: DEFAULT_SCHEDULE_CAPACITY,
            creation_time: TimePoint::new(),
        }
    }
}

impl<S: DynamicStorageFamily + Debug> TimeControllerConfig<S> {
    pub fn capacity(mut self, value: usize) -> Self {
        self.capacity = value;
        self
    }

    pub fn creation_time(mut self, value: TimePoint) -> Self {
        self.creation_time = value;
        self
    }

    pub fn storage_config(
        mut self,
        value: <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration,
    ) -> Self {
        self.storage_config = value;
        self
    }

    pub fn get_storage_config(
        &self,
    ) -> &<S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration {
        &self.storage_config
    }
}

impl<S: DynamicStorageFamily + Debug> NamedConceptConfiguration for TimeControllerConfig<S> {
    fn prefix(mut self, value: &FileName) -> Self {
        let config = self.storage_config.prefix(value);
        self.storage_config = config;
        self
    }

    fn get_prefix(&self) -> &FileName {
        self.storage_config.get_prefix()
    }

    fn suffix(mut self, value: &FileName) -> Self {
        let config = self.storage_config.suffix(value);
        self.storage_config = config;
        self
    }

    fn get_suffix(&self) -> &FileName {
        self.storage_config.get_suffix()
    }

    fn path_hint(mut self, value: &Path) -> Self {
        let config = self.storage_config.path_hint(value);
        self.storage_config = config;
        self
    }

    fn get_path_hint(&self) -> &Path {
        self.storage_config.get_path_hint()
    }
}

#[repr(C)]
#[derive(Debug, ZeroCopySend, AtomicCopy, Clone, Copy)]
pub(crate) struct ScheduledTimepoint {
    pub(crate) trigger_name: FileName,
    pub(crate) timeout_in_ns_after_creation: u64,
}

#[repr(C)]
#[derive(Debug, ZeroCopySend)]
pub struct SimulationClockState {
    creation_time: TimePoint,
    nanoseconds_since_creation: AtomicU64,
    scheduled_timepoints: RelocatableVec<RelocatableByteAtomic<ScheduledTimepoint>>,
    generation_counters: RelocatableVec<AtomicU64>,
    index_list: UniqueIndexSet,
    global_generation_counter: AtomicU64,
    name_generator_counter: AtomicU64,
    time_controller_owner: AtomicU64,
    whatever: u64,
}

#[derive(Debug)]
pub struct SimulationClockBuilder<E: Event, S: DynamicStorageFamily + Debug> {
    name: FileName,
    config: TimeControllerConfig<S>,
    event_config: E::Configuration,
    timeout: Duration,
    _event: PhantomData<E>,
}

impl<E: Event + 'static, S: DynamicStorageFamily + Debug> ClockBuilder<E, SimulationClock<E, S>>
    for SimulationClockBuilder<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    fn new(name: &FileName) -> Self {
        Self {
            name: *name,
            config: TimeControllerConfig::default(),
            event_config: E::Configuration::default(),
            timeout: Duration::ZERO,
            _event: PhantomData,
        }
    }

    fn config(mut self, config: &TimeControllerConfig<S>) -> Self {
        self.config = config.clone();
        self
    }

    fn event_config(mut self, config: &<E>::Configuration) -> Self {
        self.event_config = config.clone();
        self
    }

    fn open_clock(self) -> Result<SimulationClock<E, S>, ClockBuilderOpenClockError> {
        let msg = "Unable to open the simulation clock";
        match self.open_or_create_clock_state_storage() {
            Ok(storage) => Ok(SimulationClock {
                name: self.name,
                state: storage,
                event_config: self.event_config,
            }),
            Err(DynamicStorageOpenOrCreateError::DynamicStorageCreateError(
                DynamicStorageCreateError::InsufficientPermissions,
            )) => {
                fail!(from self, with ClockBuilderOpenClockError::InsufficientPermissions,
                    "{msg} due to insufficient permissions for opening/creating the clock state.");
            }
            Err(DynamicStorageOpenOrCreateError::DynamicStorageOpenError(
                DynamicStorageOpenError::InitializationNotYetFinalized,
            )) => {
                fail!(from self, with ClockBuilderOpenClockError::ClockStateNotInitialized,
                    "{msg} because another process creates the clock state and has not finished yet. Maybe try it again.");
            }
            Err(DynamicStorageOpenOrCreateError::DynamicStorageOpenError(
                DynamicStorageOpenError::VersionMismatch,
            )) => {
                fail!(from self, with ClockBuilderOpenClockError::VersionMismatch,
                    "{msg} because the iceoryx2 versions mismatch.");
            }
            Err(_) => {
                fail!(from self, with ClockBuilderOpenClockError::InternalError,
                    "{msg} due to an internal error while opening/creating the clock state.");
            }
        }
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> SimulationClockBuilder<E, S> {
    /// The timeout defines how long the [`SimulationClockBuilder`] should wait for
    /// [`DynamicStorageBuilder::create()`] to finalize the initialization of the
    /// [`SimulationClockState`] storage. This is required when the storage is created
    /// and initialized concurrently from another process.
    /// By default it is set to [`Duration::ZERO`].
    pub fn timeout(mut self, value: Duration) -> Self {
        self.timeout = value;
        self
    }

    fn open_or_create_clock_state_storage(
        &self,
    ) -> Result<S::Storage<SimulationClockState>, DynamicStorageOpenOrCreateError> {
        let capacity = self.config.capacity;
        Ok(fail!(from self,
                when
                <S::Storage<SimulationClockState> as DynamicStorage<SimulationClockState>>::Builder::new(
                    &self.name,
                )
                .config(&self.config.storage_config)
                .has_ownership(false)
                .supplementary_size(
                    RelocatableVec::<RelocatableByteAtomic<ScheduledTimepoint>>::const_memory_size(capacity)
                        + RelocatableByteAtomic::<ScheduledTimepoint>::const_memory_size() * capacity
                        + RelocatableVec::<AtomicU64>::const_memory_size(capacity)
                        + UniqueIndexSet::const_memory_size(capacity),
                )
                .timeout(self.timeout)
                .initializer(
                    |state: &mut MaybeUninit<SimulationClockState>, allocator: &mut BumpAllocator| {
                        static WHATEVER: AtomicU64 = AtomicU64::new(0);
                        state.write(SimulationClockState {
                            creation_time: self.config.creation_time,
                            nanoseconds_since_creation: AtomicU64::new(0),
                            scheduled_timepoints: unsafe {
                                RelocatableVec::<RelocatableByteAtomic<ScheduledTimepoint>>::new_uninit(capacity)
                            },
                            generation_counters: unsafe { RelocatableVec::<AtomicU64>::new_uninit(capacity) },
                            index_list: unsafe { UniqueIndexSet::new_uninit(capacity) },
                            global_generation_counter: AtomicU64::new(1),
                            name_generator_counter: AtomicU64::new(0),
                            time_controller_owner: AtomicU64::new(OwnerId::EMPTY.value()),
                            whatever: WHATEVER.fetch_add(1, Ordering::Relaxed)
                        });
                        let state = unsafe { state.assume_init_mut() };

                        if unsafe { state.scheduled_timepoints.init(allocator) }.is_err()
                            || unsafe { state.index_list.init(allocator) }.is_err()
                            || unsafe { state.generation_counters.init(allocator) }.is_err()
                        {
                            debug!(from self, "Unable to initialize the simulation clock state.");
                            return false;
                        }

                        for i in 0..capacity {
                            unsafe {
                                state
                                    .scheduled_timepoints
                                    .push_unchecked(RelocatableByteAtomic::<ScheduledTimepoint>::new_uninit());
                                if state.scheduled_timepoints[i].init(allocator, ScheduledTimepoint {
                                    trigger_name: FileName::new_unchecked_const(b"empty"),
                                    timeout_in_ns_after_creation: 0,

                                }).is_err() {
                                    debug!(from self, "Unable to initialize the simulation clock state.");
                                    return false;
                                }
                                state.generation_counters.push_unchecked(AtomicU64::new(0));
                            }
                        }

                        true
                    },
                )
                .open_or_create(),
                "Unable to open/create the simulation clock state."))
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct SimulationClock<E: Event, S: DynamicStorageFamily + Debug> {
    name: FileName,
    state: S::Storage<SimulationClockState>,
    event_config: E::Configuration,
}

unsafe impl<E: Event, S: DynamicStorageFamily + Debug> Send for SimulationClock<E, S> {}
unsafe impl<E: Event, S: DynamicStorageFamily + Debug> Sync for SimulationClock<E, S> {}
impl<E: Event, S: DynamicStorageFamily + Debug> SteppedClock for SimulationClock<E, S> {}

impl<E: Event, S: DynamicStorageFamily + Debug> Abandonable for SimulationClock<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        unsafe {
            <S::Storage<SimulationClockState> as Abandonable>::abandon_in_place(NonNull::from_mut(
                &mut this.state,
            ))
        }
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> ClockListenerSchedule for SimulationClock<E, S> {
    fn schedule_on<'a>(
        &'a self,
        timeout: Timeout,
        listener_name: &FileName,
    ) -> Result<ScheduleOnHandle<'a>, ClockListenerScheduleError> {
        let msg = "Failed to schedule a timeout on a listener";
        let state = self.state.get();
        let timeout = self.translate_timeout(timeout);

        if timeout <= self.now_impl() {
            let notifier = fail!(from self, when create_notifier::<E>(listener_name, &self.event_config, self, msg),
                        with ClockListenerScheduleError::NotificationFailed,
                        "{msg} since the timeout has already expired and the notifier could not be created.");
            fail!(from self, when notifier.wake_up(), with ClockListenerScheduleError::NotificationFailed,
                "{msg} since the timeout has already expired but notifying the listener failed.");
            return Ok(ScheduleOnHandle::TranslatedTimeout(Timeout::By(
                Duration::ZERO,
            )));
        }

        let counter = state
            .global_generation_counter
            .fetch_add(1, Ordering::SeqCst);

        let index = fail!(from self, when self.write_state(timeout, listener_name, counter),
            with ClockListenerScheduleError::ClockScheduleCapacityExceeded,
            "Timeout cannot be scheduled because the capacity would be exceeded.");

        // Check `now` again because the timeout could have expired while writing the clock state. If so, notify
        // the listener.
        if timeout <= self.now_impl() {
            if state.generation_counters[index as usize]
                .compare_exchange(counter, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                unsafe {
                    state
                        .index_list
                        .release_raw_index(index, ReleaseMode::Default);
                }
                let notifier = fail!(from self, when create_notifier::<E>(listener_name, &self.event_config, self, msg),
                            with ClockListenerScheduleError::NotificationFailed,
                            "{msg} since the timeout has already expired and the notifier could not be created.");
                fail!(from self, when notifier.wake_up(), with ClockListenerScheduleError::NotificationFailed,
                    "{msg} since the timeout has already expired but notifying the listener failed.");
            }
            return Ok(ScheduleOnHandle::TranslatedTimeout(Timeout::By(
                Duration::ZERO,
            )));
        }

        let guard = Guard {
            generation_counter: counter,
            index,
            generation_counters: &state.generation_counters,
            index_list: &state.index_list,
        };

        Ok(ScheduleOnHandle::Guard(Box::new(guard)))
    }
}

impl<E: Event + 'static, S: DynamicStorageFamily + Debug> ClockReactorSchedule
    for SimulationClock<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    fn schedule<'a>(
        &'a self,
        timeout: Timeout,
    ) -> Result<ScheduleHandle<'a>, ClockReactorScheduleError> {
        let msg = "Timeout cannot be scheduled";

        let state = self.state.get();
        let timeout = self.translate_timeout(timeout);

        let id = state.name_generator_counter.fetch_add(1, Ordering::Relaxed);
        let listener_name =
            unsafe { FileName::new_unchecked_const(format!("{}_{}", self.name, id).as_bytes()) };
        let listener = match create_reactor_attachment::<E>(&listener_name, &self.event_config) {
            Ok(l) => l,
            Err(e) => {
                fail!(from self, with ClockReactorScheduleError::ListenerAttachmentFailed,
                    "{msg} because attaching the listener to the reactor failed: {e:?}");
            }
        };

        if timeout <= self.now_impl() {
            return Ok(ScheduleHandle::TranslatedTimeout(Timeout::By(
                Duration::ZERO,
            )));
        }

        let counter = state
            .global_generation_counter
            .fetch_add(1, Ordering::SeqCst);

        let index = fail!(from self, when self.write_state(timeout, &listener_name, counter),
            with ClockReactorScheduleError::ClockScheduleCapacityExceeded,
            "Timeout cannot be scheduled because the capacity would be exceeded.");

        // Check `now` again because the timeout could have expired while writing the clock state.
        if timeout <= self.now_impl() {
            if state.generation_counters[index as usize]
                .compare_exchange(counter, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                unsafe {
                    state
                        .index_list
                        .release_raw_index(index, ReleaseMode::Default);
                };
            }
            return Ok(ScheduleHandle::TranslatedTimeout(Timeout::By(
                Duration::ZERO,
            )));
        }

        let guard = Guard {
            generation_counter: counter,
            index,
            generation_counters: &state.generation_counters,
            index_list: &state.index_list,
        };

        Ok(ScheduleHandle::GuardAndListener((
            Box::new(guard),
            listener,
        )))
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> ClockNow for SimulationClock<E, S> {
    fn now(&self) -> Result<TimePoint, ClockNowError> {
        Ok(self.now_impl())
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> SimulationClock<E, S> {
    fn translate_timeout(&self, timeout: Timeout) -> TimePoint {
        match timeout {
            Timeout::At(timepoint) => timepoint,
            Timeout::By(duration) => self.now_impl() + duration,
        }
    }

    fn write_state(
        &self,
        timeout: TimePoint,
        listener_name: &FileName,
        generation_counter: u64,
    ) -> Result<u32, ()> {
        let timepoint = ScheduledTimepoint {
            trigger_name: *listener_name,
            timeout_in_ns_after_creation: timeout.as_nanos() as u64,
        };

        let index = match unsafe { self.state.get().index_list.acquire_raw_index() } {
            Ok(idx) => idx,
            Err(_) => {
                fail!(from self, with (),
                    "Trigger {} cannot be scheduled since it would exceed the max. amount of triggers.",
                    listener_name);
            }
        };

        self.state.get().scheduled_timepoints[index as usize].write(timepoint);
        // SYNC POINT: write scheduled_timepoints
        self.state.get().generation_counters[index as usize]
            .store(generation_counter, Ordering::SeqCst);
        Ok(index)
    }

    fn now_impl(&self) -> TimePoint {
        let state = self.state.get();
        state.creation_time
            + Duration::from_nanos(state.nanoseconds_since_creation.load(Ordering::SeqCst))
    }
}

impl<E: Event + 'static, S: DynamicStorageFamily + Debug> Clock<E> for SimulationClock<E, S>
where
    E::Listener: SynchronousMultiplexing,
{
    type Configuration = TimeControllerConfig<S>;
    type Builder = SimulationClockBuilder<E, S>;
    const HAS_TIME_CONTROLLER_SUPPORT: bool = true;

    fn blocking_sleep(&self, timeout: Timeout) -> Result<(), ClockBlockingSleepError> {
        let msg = "Blocking sleep failed";
        let id = self
            .state
            .get()
            .name_generator_counter
            .fetch_add(1, Ordering::Relaxed);
        let listener_name =
            unsafe { FileName::new_unchecked_const(format!("{}_{}", self.name, id).as_bytes()) };
        let listener = match create_waiter::<E>(&listener_name, &self.event_config) {
            Ok(l) => l,
            Err(e) => {
                fail!(from self, with ClockBlockingSleepError::ScheduleTimeoutFailed,
                    "{msg} because the listener could not be created: {e:?}");
            }
        };
        let guard = fail!(from self, when self.schedule_on(timeout, &listener_name),
            with ClockBlockingSleepError::ScheduleTimeoutFailed,
            "{msg} because the timeout could not be scheduled.");
        match guard {
            ScheduleOnHandle::TranslatedTimeout(_) => {
                // timeout has already expired
                Ok(())
            }
            ScheduleOnHandle::Guard(_g) => match listener.blocking_wait(&mut |_| {}) {
                Ok(_) => Ok(()),
                Err(ListenerWaitError::InterruptSignal) => {
                    fail!(from self, with ClockBlockingSleepError::InterruptedBySignal,
                            " because the function was interrupted by a signal.");
                }
                Err(_) => {
                    fail!(from self, with ClockBlockingSleepError::InternalError,
                            " due to an internal failure.");
                }
            },
        }
    }
}

pub const TIME_CONTROLLER_STATE_NAME: FileName =
    unsafe { FileName::new_unchecked_const(b"time_controller") };

impl<E: Event, S: DynamicStorageFamily + Debug> TimeControllerBuilder
    for SimulationClockBuilder<E, S>
{
    type TimeController = SimulationTimeController<E, S>;

    fn create_time_controller(
        self,
        owner_id: OwnerId,
    ) -> Result<SimulationTimeController<E, S>, TimeControllerBuilderCreateError> {
        let origin = "SimulationTimeControllerBuilder::create_time_controller()";
        let msg = "Unable to create the time controller for the simulation clock";

        match self.open_or_create_time_controller(owner_id) {
            Ok(time_controller) => Ok(time_controller),
            Err(TimeControllerBuilderOpenOrCreateError::AlreadyOpenedByAnotherInstance)
            | Err(TimeControllerBuilderOpenOrCreateError::ClockStateNotInitialized) => {
                fail!(from origin, with TimeControllerBuilderCreateError::AlreadyCreatedByAnotherInstance,
                    "{msg} because it already exists.");
            }
            Err(TimeControllerBuilderOpenOrCreateError::InsufficientPermissions) => {
                fail!(from origin, with TimeControllerBuilderCreateError::InsufficientPermissions,
                    "{msg} due to insufficient permissions.");
            }
            Err(TimeControllerBuilderOpenOrCreateError::VersionMismatch) => {
                fail!(from origin, with TimeControllerBuilderCreateError::VersionMismatch,
                    "{msg} because the iceoryx2 versions mismatch.");
            }
            Err(TimeControllerBuilderOpenOrCreateError::InternalError) => {
                fail!(from origin, with TimeControllerBuilderCreateError::InternalError,
                    "{msg} due to an internal error.");
            }
        }
    }

    fn open_time_controller(
        self,
        owner_id: OwnerId,
    ) -> Result<SimulationTimeController<E, S>, TimeControllerBuilderOpenError> {
        let msg = "Unable to open the time controller for the simulation clock";

        let storage = <S::Storage<SimulationClockState> as DynamicStorage<SimulationClockState>>::Builder::new(&self.name)
            .config(&self.config.storage_config)
            .open(AccessMode::ReadWrite);
        match storage {
            Err(DynamicStorageOpenError::DoesNotExist) => {
                fail!(from self, with TimeControllerBuilderOpenError::TimeControllerDoesNotExist,
                    "{msg} because it does not exist.");
            }
            Err(DynamicStorageOpenError::InitializationNotYetFinalized) => {
                fail!(from self, with TimeControllerBuilderOpenError::ClockStateNotInitialized,
                    "{msg} because another process creates the clock state and has not finished yet. Maybe try it again.");
            }
            Err(DynamicStorageOpenError::VersionMismatch) => {
                fail!(from self, with TimeControllerBuilderOpenError::VersionMismatch,
                    "{msg} because the iceoryx2 versions mismatch.");
            }
            Err(DynamicStorageOpenError::InternalError) => {
                fail!(from self, with TimeControllerBuilderOpenError::InternalError,
                    "{msg} due to an internal error while opening the clock state.");
            }
            Ok(s) => {
                match s.get().time_controller_owner.compare_exchange(
                    OwnerId::EMPTY.value(),
                    owner_id.value(),
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                ) {
                    Ok(_) => Ok(SimulationTimeController {
                        clock_state: s,
                        event_config: self.event_config,
                    }),
                    Err(_) => {
                        fail!(from self, with TimeControllerBuilderOpenError::AlreadyOpenedByAnotherInstance,
                            "{msg} because it is already opened.");
                    }
                }
            }
        }
    }

    fn open_or_create_time_controller(
        self,
        owner_id: OwnerId,
    ) -> Result<SimulationTimeController<E, S>, TimeControllerBuilderOpenOrCreateError> {
        let msg = "Unable to open/create the time controller for the simulation clock";

        // Create and initialize clock storage
        let storage = match self.open_or_create_clock_state_storage() {
            Ok(s) => s,
            Err(DynamicStorageOpenOrCreateError::DynamicStorageCreateError(
                DynamicStorageCreateError::InsufficientPermissions,
            )) => {
                fail!(from self, with TimeControllerBuilderOpenOrCreateError::InsufficientPermissions,
                    "{msg} due to insufficient permissions for opening/creating the clock state.");
            }
            Err(DynamicStorageOpenOrCreateError::DynamicStorageOpenError(
                DynamicStorageOpenError::InitializationNotYetFinalized,
            )) => {
                fail!(from self, with TimeControllerBuilderOpenOrCreateError::ClockStateNotInitialized,
                    "{msg} because another process creates the clock state and has not finished yet. Maybe try it again.");
            }
            Err(DynamicStorageOpenOrCreateError::DynamicStorageOpenError(
                DynamicStorageOpenError::VersionMismatch,
            )) => {
                fail!(from self, with TimeControllerBuilderOpenOrCreateError::VersionMismatch,
                    "{msg} because the iceoryx2 versions mismatch.");
            }
            Err(_) => {
                fail!(from self, with TimeControllerBuilderOpenOrCreateError::InternalError,
                    "{msg} due to an internal error while opening/creating the clock state.");
            }
        };
        match storage.get().time_controller_owner.compare_exchange(
            OwnerId::EMPTY.value(),
            owner_id.value(),
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => Ok(SimulationTimeController {
                clock_state: storage,
                event_config: self.event_config,
            }),
            Err(_) => {
                fail!(from self, with TimeControllerBuilderOpenOrCreateError::AlreadyOpenedByAnotherInstance,
                            "{msg} because it already exists.");
            }
        }
    }

    fn owner_id(&self) -> Result<Option<OwnerId>, TimeControllerBuilderOpenError> {
        let msg = "Unable to obtain the time controller owner id because the clock state storage could not be opened:";
        let storage = <S::Storage<SimulationClockState> as DynamicStorage<SimulationClockState>>::Builder::new(&self.name)
            .config(&self.config.storage_config)
            .open(AccessMode::ReadWrite);
        match storage {
            Ok(s) => Ok(OwnerId::new(s.get().time_controller_owner.load(Ordering::SeqCst)).ok()),
            Err(DynamicStorageOpenError::DoesNotExist) => {
                fail!(from self, with TimeControllerBuilderOpenError::TimeControllerDoesNotExist,
                    "{msg} it does not exist.");
            }
            Err(DynamicStorageOpenError::InitializationNotYetFinalized) => {
                fail!(from self, with TimeControllerBuilderOpenError::ClockStateNotInitialized,
                    "{msg} another process creates it and has not finished yet. Maybe try it again.");
            }
            Err(DynamicStorageOpenError::VersionMismatch) => {
                fail!(from self, with TimeControllerBuilderOpenError::VersionMismatch,
                    "{msg} the iceoryx2 versions mismatch.");
            }
            Err(DynamicStorageOpenError::InternalError) => {
                fail!(from self, with TimeControllerBuilderOpenError::InternalError,
                    "{msg} an internal error occurred.");
            }
        }
    }

    unsafe fn reset_owner(
        &self,
        old_owner: OwnerId,
    ) -> Result<bool, TimeControllerBuilderOpenError> {
        let msg = "Unable to reset the time controller owner because the clock state storage could not be opened:";
        let storage = <S::Storage<SimulationClockState> as DynamicStorage<SimulationClockState>>::Builder::new(&self.name)
            .config(&self.config.storage_config)
            .open(AccessMode::ReadWrite);
        match storage {
            Ok(s) => Ok(s
                .get()
                .time_controller_owner
                .compare_exchange(
                    old_owner.value(),
                    OwnerId::EMPTY.value(),
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                )
                .is_ok()),
            Err(DynamicStorageOpenError::DoesNotExist) => {
                fail!(from self, with TimeControllerBuilderOpenError::TimeControllerDoesNotExist,
                    "{msg} it does not exist.");
            }
            Err(DynamicStorageOpenError::InitializationNotYetFinalized) => {
                fail!(from self, with TimeControllerBuilderOpenError::ClockStateNotInitialized,
                    "{msg} another process creates it and has not finished yet. Maybe try it again.");
            }
            Err(DynamicStorageOpenError::VersionMismatch) => {
                fail!(from self, with TimeControllerBuilderOpenError::VersionMismatch,
                    "{msg} the iceoryx2 versions mismatch.");
            }
            Err(DynamicStorageOpenError::InternalError) => {
                fail!(from self, with TimeControllerBuilderOpenError::InternalError,
                    "{msg} an internal error occurred.");
            }
        }
    }
}

#[derive(Debug)]
pub struct SimulationTimeController<E: Event, S: DynamicStorageFamily + Debug> {
    clock_state: S::Storage<SimulationClockState>,
    event_config: E::Configuration,
}

impl<E: Event, S: DynamicStorageFamily + Debug> Drop for SimulationTimeController<E, S> {
    fn drop(&mut self) {
        self.clock_state
            .get()
            .time_controller_owner
            .store(OwnerId::EMPTY.value(), Ordering::SeqCst);
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> Abandonable for SimulationTimeController<E, S> {
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        unsafe {
            <S::Storage<SimulationClockState> as Abandonable>::abandon_in_place(NonNull::from_mut(
                &mut this.clock_state,
            ))
        }
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> TimeController for SimulationTimeController<E, S> {
    type E = E;

    fn advance(&self, duration: Duration) -> Result<TimePoint, TimeControllerAdvanceError> {
        let msg = "Failed to advance time";

        let state = self.clock_state.get();
        let old_simulated_time = state
            .nanoseconds_since_creation
            .fetch_add(duration.as_nanos() as u64, Ordering::SeqCst);

        // iterate scheduled time points and notify
        let capacity = state.scheduled_timepoints.capacity();
        for i in 0..capacity {
            // SYNC POINT: read scheduled_timepoints
            let counter = state.generation_counters[i].load(Ordering::SeqCst);
            if counter == 0 {
                continue;
            }
            let timepoint = state.scheduled_timepoints[i].read();
            if state.generation_counters[i].load(Ordering::SeqCst) != counter {
                // guard deregistered trigger
                continue;
            }
            let timepoint = unsafe { timepoint.assume_consistent() };
            let trigger_name = timepoint.trigger_name;
            let timeout = timepoint.timeout_in_ns_after_creation;

            if old_simulated_time + duration.as_nanos().min(u64::MAX as u128) as u64 >= timeout
                && state.generation_counters[i]
                    .compare_exchange(counter, 0, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
            {
                unsafe {
                    state
                        .index_list
                        .release_raw_index(i as u32, ReleaseMode::Default)
                };
                let notifier = fail!(from self,
                    when create_notifier::<E>(&trigger_name, &self.event_config, self, msg),
                    with TimeControllerAdvanceError::NotificationFailed,
                    "{msg} because a notifier could not be created.");
                fail!(from self, when notifier.wake_up(), with TimeControllerAdvanceError::NotificationFailed,
                    "{msg} because a scheduled notification failed.");
            }
        }

        Ok(TimePoint::from_nanos(old_simulated_time as u128))
    }
}

impl<E: Event, S: DynamicStorageFamily + Debug> NamedConceptMgmt
    for SimulationTimeController<E, S>
{
    type Configuration = TimeControllerConfig<S>;

    unsafe fn remove_cfg(
        name: &FileName,
        cfg: &Self::Configuration,
    ) -> Result<bool, crate::named_concept::NamedConceptRemoveError> {
        let config =
            <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default()
                .prefix(cfg.get_prefix())
                .suffix(cfg.get_suffix())
                .path_hint(cfg.get_path_hint());
        unsafe { S::Storage::<SimulationClockState>::remove_cfg(name, &config) }
    }

    fn list_cfg(
        cfg: &Self::Configuration,
    ) -> Result<Vec<FileName>, crate::named_concept::NamedConceptListError> {
        let config =
            <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default()
                .prefix(cfg.get_prefix())
                .suffix(cfg.get_suffix())
                .path_hint(cfg.get_path_hint());
        S::Storage::<SimulationClockState>::list_cfg(&config)
    }

    fn does_exist_cfg(
        name: &FileName,
        cfg: &Self::Configuration,
    ) -> Result<bool, crate::named_concept::NamedConceptDoesExistError> {
        let config =
            <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default()
                .prefix(cfg.get_prefix())
                .suffix(cfg.get_suffix())
                .path_hint(cfg.get_path_hint());
        S::Storage::<SimulationClockState>::does_exist_cfg(name, &config)
    }

    fn remove_path_hint(
        _value: &Path,
    ) -> Result<(), crate::named_concept::NamedConceptPathHintRemoveError> {
        Ok(())
    }
}
