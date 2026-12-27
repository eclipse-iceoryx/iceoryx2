// Copyright (c) 2023 Contributors to the Eclipse Foundation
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

use iceoryx2_bb_testing_macros::conformance_tests;

#[allow(clippy::module_inception)]
#[conformance_tests]
pub mod reactor_trait {
    use alloc::sync::Arc;
    use alloc::vec;
    use alloc::vec::Vec;
    use core::fmt::Debug;
    use core::time::Duration;
    use iceoryx2_bb_concurrency::atomic::AtomicU64;
    use iceoryx2_bb_concurrency::atomic::Ordering;
    use iceoryx2_bb_posix::barrier::BarrierBuilder;
    use iceoryx2_bb_posix::barrier::BarrierHandle;
    use iceoryx2_bb_posix::clock::Time;
    use iceoryx2_bb_posix::clock::nanosleep;
    use iceoryx2_bb_posix::file_descriptor::FileDescriptorBased;
    use iceoryx2_bb_posix::ipc_capable::Handle;
    use iceoryx2_bb_posix::mutex::MutexBuilder;
    use iceoryx2_bb_posix::mutex::MutexHandle;
    use iceoryx2_bb_posix::testing::generate_file_path;
    use iceoryx2_bb_posix::thread::thread_scope;
    use iceoryx2_bb_system_types::file_name::FileName;
    use iceoryx2_bb_testing::assert_that;
    use iceoryx2_bb_testing_macros::conformance_test;
    use iceoryx2_cal::clock::{
        Clock, ClockBuilder, ClockBuilderOpenClockError, simulation_clock::SimulationClockState,
    };
    use iceoryx2_cal::dynamic_storage::DynamicStorageFamily;
    use iceoryx2_cal::event::Event;
    use iceoryx2_cal::event::EventId;
    use iceoryx2_cal::event::ListenerWaitInterface;
    use iceoryx2_cal::event::UnixDatagramShmCountingBitSet;
    use iceoryx2_cal::event::{ListenerBuilder, Notifier, NotifierBuilder};
    use iceoryx2_cal::named_concept::{
        NamedConceptBuilder, NamedConceptConfiguration, NamedConceptMgmt,
    };
    use iceoryx2_cal::reactor::{Reactor, *};
    use iceoryx2_cal::testing::generate_isolated_config;

    const INFINITE_TIMEOUT: Duration = Duration::from_secs(3600 * 24);
    const NUMBER_OF_ATTACHMENTS: usize = 32;

    type E = UnixDatagramShmCountingBitSet;

    struct NotifierListenerPair {
        notifier: <E as Event>::Notifier,
        listener: <E as Event>::Listener,
    }

    impl NotifierListenerPair {
        fn new<C: Clock<E> + 'static>(
            event_config: &<E as NamedConceptMgmt>::Configuration,
            clock: Arc<C>,
        ) -> Self {
            let name = generate_file_path().file_name();
            let listener = <E as Event>::ListenerBuilder::new(&name)
                .config(event_config)
                .create(clock)
                .unwrap();
            let notifier = <E as Event>::NotifierBuilder::new(&name)
                .config(event_config)
                .open()
                .unwrap();

            Self { listener, notifier }
        }
    }

    pub trait ClockFactory<C: Clock<E>> {
        fn new(event_config: &<E as NamedConceptMgmt>::Configuration) -> Self;
        fn open_clock(&self) -> Result<C, ClockBuilderOpenClockError>;
    }

    pub struct TestableSimulationClockTests<C: Clock<E>, S: DynamicStorageFamily + Debug> {
        name: FileName,
        config: C::Configuration,
        storage_config: <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration,
        event_config: <E as NamedConceptMgmt>::Configuration,
    }
    impl<C: Clock<E>, S: DynamicStorageFamily + Debug> ClockFactory<C>
        for TestableSimulationClockTests<C, S>
    {
        fn new(event_config: &<E as NamedConceptMgmt>::Configuration) -> Self {
            let name = generate_file_path().file_name();
            let config = generate_isolated_config::<C::Configuration>();
            let storage_config =
                <S::Storage<SimulationClockState> as NamedConceptMgmt>::Configuration::default()
                    .prefix(config.get_prefix())
                    .suffix(config.get_suffix())
                    .path_hint(config.get_path_hint());
            Self {
                name,
                config,
                storage_config,
                event_config: event_config.clone(),
            }
        }
        fn open_clock(&self) -> Result<C, ClockBuilderOpenClockError> {
            C::Builder::new(&self.name)
                .config(&self.config)
                .event_config(&self.event_config)
                .open_clock()
        }
    }
    impl<C: Clock<E>, S: DynamicStorageFamily + Debug> Drop for TestableSimulationClockTests<C, S> {
        fn drop(&mut self) {
            unsafe {
                <S::Storage<SimulationClockState> as NamedConceptMgmt>::remove_cfg(
                    &self.name,
                    &self.storage_config,
                )
                .unwrap();
            }
        }
    }

    pub struct PosixClockTest<C: Clock<E>> {
        name: FileName,
        config: C::Configuration,
        event_config: <E as NamedConceptMgmt>::Configuration,
    }
    impl<C: Clock<E>> ClockFactory<C> for PosixClockTest<C> {
        fn new(event_config: &<E as NamedConceptMgmt>::Configuration) -> Self {
            let name = generate_file_path().file_name();
            let config = generate_isolated_config::<C::Configuration>();
            Self {
                name,
                config,
                event_config: event_config.clone(),
            }
        }
        fn open_clock(&self) -> Result<C, ClockBuilderOpenClockError> {
            C::Builder::new(&self.name)
                .config(&self.config)
                .event_config(&self.event_config)
                .open_clock()
        }
    }

    #[conformance_test]
    pub fn attach_and_detach_works<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let mut listeners = vec![];
        let mut guards = vec![];
        for _ in 0..NUMBER_OF_ATTACHMENTS {
            let name = generate_file_path().file_name();
            listeners.push(
                <E as Event>::ListenerBuilder::new(&name)
                    .config(&config)
                    .create(clock.clone())
                    .unwrap(),
            );
        }

        assert_that!(sut.is_empty(), eq true);
        for (i, listener) in listeners.iter().enumerate().take(NUMBER_OF_ATTACHMENTS) {
            assert_that!(sut.len(), eq i);
            guards.push(sut.attach(listener));
            assert_that!(sut.is_empty(), eq false);
        }

        for i in 0..NUMBER_OF_ATTACHMENTS {
            assert_that!(sut.len(), eq NUMBER_OF_ATTACHMENTS - i);
            assert_that!(sut.is_empty(), eq false);
            guards.pop();
        }
        assert_that!(sut.is_empty(), eq true);
        assert_that!(sut.len(), eq 0);
    }

    #[conformance_test]
    pub fn attach_the_same_attachment_twice_fails<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();

        let name = generate_file_path().file_name();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let listener = <E as Event>::ListenerBuilder::new(&name)
            .config(&config)
            .create(clock)
            .unwrap();

        let _guard = sut.attach(&listener).unwrap();
        let result = sut.attach(&listener);

        assert_that!(result.err(), eq Some(ReactorAttachError::AlreadyAttached));
    }

    fn wait_does_not_block_when_triggered_single<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize,
    >(
        mut wait_call: F,
    ) {
        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let attachment = NotifierListenerPair::new::<C>(&config, clock.clone());
        attachment.notifier.notify(EventId::new(7)).unwrap();

        let _guard = sut.attach(&attachment.listener);

        let mut triggered_fds = vec![];
        let number_of_triggers = wait_call(&sut, &mut triggered_fds);
        assert_that!(number_of_triggers, eq 1);
        assert_that!(triggered_fds, len 1);
        assert_that!(triggered_fds[0], eq unsafe { attachment. listener.file_descriptor().native_handle() });
    }

    #[conformance_test]
    pub fn try_wait_does_not_block_when_triggered_single<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_does_not_block_when_triggered_single::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.try_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn timed_wait_does_not_block_when_triggered_single<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_does_not_block_when_triggered_single::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.timed_wait(
                    |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                    INFINITE_TIMEOUT,
                )
                .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn blocking_wait_does_not_block_when_triggered_single<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_does_not_block_when_triggered_single::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    fn wait_activates_as_long_as_there_is_data_to_read<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize,
    >(
        mut wait_call: F,
    ) {
        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let attachment = NotifierListenerPair::new::<C>(&config, clock.clone());
        attachment.notifier.notify(EventId::new(4)).unwrap();

        let _guard = sut.attach(&attachment.listener);

        for _ in 0..4 {
            let mut triggered_fds = vec![];
            let number_of_triggers = wait_call(&sut, &mut triggered_fds);
            assert_that!(number_of_triggers, eq 1);

            assert_that!(triggered_fds, len 1);
            assert_that!(triggered_fds[0], eq unsafe { attachment. listener.file_descriptor().native_handle() });
        }

        attachment.listener.try_wait(&mut |_| {}).unwrap();
        let mut triggered_fds = vec![];
        assert_that!(
            sut.try_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() })),
            is_ok
        );

        assert_that!(triggered_fds, is_empty);
    }

    #[conformance_test]
    pub fn try_wait_activates_as_long_as_there_is_data_to_read<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_activates_as_long_as_there_is_data_to_read::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.try_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn timed_wait_activates_as_long_as_there_is_data_to_read<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_activates_as_long_as_there_is_data_to_read::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.timed_wait(
                    |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                    INFINITE_TIMEOUT,
                )
                .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn blocking_wait_activates_as_long_as_there_is_data_to_read<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_activates_as_long_as_there_is_data_to_read::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    fn wait_does_not_block_when_triggered_many<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize,
    >(
        mut wait_call: F,
    ) {
        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let mut attachments = vec![];
        for _ in 0..NUMBER_OF_ATTACHMENTS {
            let attachment = NotifierListenerPair::new::<C>(&config, clock.clone());
            attachment.notifier.notify(EventId::new(1)).unwrap();
            attachments.push(attachment);
        }

        let mut guards = vec![];
        for attachment in attachments.iter().take(NUMBER_OF_ATTACHMENTS) {
            guards.push(sut.attach(&attachment.listener).unwrap());
        }

        let mut triggered_fds = vec![];
        let number_of_triggers = wait_call(&sut, &mut triggered_fds);
        assert_that!(number_of_triggers, eq NUMBER_OF_ATTACHMENTS);

        assert_that!(triggered_fds, len NUMBER_OF_ATTACHMENTS);
        for attachment in attachments.iter().take(NUMBER_OF_ATTACHMENTS) {
            assert_that!(triggered_fds, contains unsafe { attachment.listener.file_descriptor().native_handle() } );
        }
    }

    #[conformance_test]
    pub fn try_wait_does_not_block_when_triggered_many<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_does_not_block_when_triggered_many::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.try_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn timed_wait_does_not_block_when_triggered_many<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_does_not_block_when_triggered_many::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.timed_wait(
                    |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                    INFINITE_TIMEOUT,
                )
                .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn blocking_wait_does_not_block_when_triggered_many<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_does_not_block_when_triggered_many::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn timed_wait_blocks_for_at_least_timeout<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        const TIMEOUT: Duration = Duration::from_millis(50);

        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let attachment = NotifierListenerPair::new::<C>(&config, clock.clone());

        let _guard = sut.attach(&attachment.listener);

        let mut triggered_fds = vec![];
        let start = Time::now().unwrap();
        assert_that!(
            sut.timed_wait(
                |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                TIMEOUT
            ),
            eq Ok(0)
        );
        assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);

        assert_that!(triggered_fds, len 0);
    }

    fn wait_triggers_until_all_data_is_consumed<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize,
    >(
        mut wait_call: F,
    ) {
        let config = generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>();
        let clock_factory = Factory::new(&config);
        let clock = Arc::new(clock_factory.open_clock().unwrap());
        let sut = <<Sut as Reactor>::Builder>::new()
            .create(clock.clone())
            .unwrap();

        let mut attachments = vec![];
        for _ in 0..NUMBER_OF_ATTACHMENTS {
            let attachment = NotifierListenerPair::new::<C>(&config, clock.clone());
            attachment.notifier.notify(EventId::new(7)).unwrap();
            attachments.push(attachment);
        }

        let mut guards = vec![];
        for attachment in attachments.iter().take(NUMBER_OF_ATTACHMENTS) {
            guards.push(sut.attach(&attachment.listener).unwrap());
        }

        for n in 0..NUMBER_OF_ATTACHMENTS {
            let mut triggered_fds = vec![];
            let number_of_triggers = wait_call(&sut, &mut triggered_fds);
            assert_that!(number_of_triggers, eq NUMBER_OF_ATTACHMENTS - n);

            assert_that!(triggered_fds, len NUMBER_OF_ATTACHMENTS - n);
            for attachment in attachments.iter().take(NUMBER_OF_ATTACHMENTS).skip(n) {
                assert_that!(triggered_fds, contains unsafe { attachment.listener.file_descriptor().native_handle() } );
            }

            attachments[n].listener.try_wait(&mut |_| {}).unwrap();
        }

        let mut triggered_fds = vec![];
        assert_that!(
            sut.try_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() })),
            is_ok
        );

        assert_that!(triggered_fds, len 0);
    }

    #[conformance_test]
    pub fn try_wait_triggers_until_all_data_is_consumed<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_triggers_until_all_data_is_consumed::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.try_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn timed_wait_triggers_until_all_data_is_consumed<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_triggers_until_all_data_is_consumed::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.timed_wait(
                    |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                    INFINITE_TIMEOUT,
                )
                .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn blocking_wait_triggers_until_all_data_is_consumed<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_triggers_until_all_data_is_consumed::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    fn wait_blocks_until_triggered<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize + Send,
    >(
        mut wait_call: F,
    ) {
        const TIMEOUT: Duration = Duration::from_millis(50);

        let name = generate_file_path().file_name();
        let barrier_handle = BarrierHandle::new();
        let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();
        let counter = AtomicU64::new(0);
        let counter_old = AtomicU64::new(0);
        let mutex_handle = MutexHandle::new();
        let config = MutexBuilder::new()
            .create(
                generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>(),
                &mutex_handle,
            )
            .unwrap();
        let clock_factory = Factory::new(&config.lock().unwrap());
        let clock = Arc::new(clock_factory.open_clock().unwrap());

        thread_scope(|s| {
            s.thread_builder().spawn(|| {
                let sut = <<Sut as Reactor>::Builder>::new()
                    .create(clock.clone())
                    .unwrap();
                let listener = <E as Event>::ListenerBuilder::new(&name)
                    .config(&config.lock().unwrap())
                    .create(clock)
                    .unwrap();
                let _guard = sut.attach(&listener);
                barrier.wait();

                let mut triggered_fds = vec![];
                let number_of_triggers = wait_call(&sut, &mut triggered_fds);
                assert_that!(number_of_triggers, eq 1);
                counter.fetch_add(1, Ordering::Relaxed);

                assert_that!(triggered_fds, len 1);
            })?;

            barrier.wait();
            nanosleep(TIMEOUT).unwrap();
            counter_old.store(counter.load(Ordering::Relaxed), Ordering::Relaxed);

            let notifier = <E as Event>::NotifierBuilder::new(&name)
                .config(&config.lock().unwrap())
                .open()
                .unwrap();
            notifier.notify(EventId::new(1)).unwrap();

            Ok(())
        })
        .unwrap();

        assert_that!(counter_old.load(Ordering::Relaxed), eq 0);
    }

    #[conformance_test]
    pub fn timed_wait_blocks_until_triggered<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_blocks_until_triggered::<Sut, C, Factory, _>(|sut: &Sut, triggered_fds| {
            sut.timed_wait(
                |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                INFINITE_TIMEOUT,
            )
            .unwrap()
        });
    }

    #[conformance_test]
    pub fn blocking_wait_blocks_until_triggered<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_blocks_until_triggered::<Sut, C, Factory, _>(|sut: &Sut, triggered_fds| {
            sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                .unwrap()
        });
    }

    fn after_one_trigger_wait_blocks_until_triggered<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize + Send,
    >(
        mut wait_call: F,
    ) {
        const TIMEOUT: Duration = Duration::from_millis(50);

        let name = generate_file_path().file_name();
        let barrier_handle = BarrierHandle::new();
        let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();
        let counter = AtomicU64::new(0);
        let counter_old = AtomicU64::new(0);
        let mutex_handle = MutexHandle::new();
        let config = MutexBuilder::new()
            .create(
                generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>(),
                &mutex_handle,
            )
            .unwrap();
        let clock_factory = Factory::new(&config.lock().unwrap());
        let clock = Arc::new(clock_factory.open_clock().unwrap());

        thread_scope(|s| {
            s.thread_builder().spawn(|| {
                let sut = <<Sut as Reactor>::Builder>::new()
                    .create(clock.clone())
                    .unwrap();
                let listener = <E as Event>::ListenerBuilder::new(&name)
                    .config(&config.lock().unwrap())
                    .create(clock)
                    .unwrap();
                let _guard = sut.attach(&listener);
                barrier.wait();
                barrier.wait();
                let mut triggered_fds = vec![];
                let number_of_triggers = wait_call(&sut, &mut triggered_fds);
                assert_that!(number_of_triggers, eq 1);
                barrier.wait();

                let mut triggered_fds = vec![];
                let number_of_triggers = wait_call(&sut, &mut triggered_fds);
                assert_that!(number_of_triggers, eq 1);
                counter.fetch_add(1, Ordering::Relaxed);

                assert_that!(triggered_fds, len 1);
            })?;

            barrier.wait();
            let notifier = <E as Event>::NotifierBuilder::new(&name)
                .config(&config.lock().unwrap())
                .open()
                .unwrap();
            notifier.notify(EventId::new(0)).unwrap();
            barrier.wait();
            barrier.wait();

            nanosleep(TIMEOUT).unwrap();
            notifier.notify(EventId::new(1)).unwrap();

            Ok(())
        })
        .unwrap();

        assert_that!(counter_old.load(Ordering::Relaxed), eq 0);
    }

    #[conformance_test]
    pub fn after_one_trigger_timed_wait_blocks_until_triggered<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        after_one_trigger_wait_blocks_until_triggered::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.timed_wait(
                    |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                    INFINITE_TIMEOUT,
                )
                .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn after_one_trigger_blocking_wait_blocks_until_triggered<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        after_one_trigger_wait_blocks_until_triggered::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }

    fn wait_blocks_until_triggered_with_many_attachments<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
        F: FnMut(&Sut, &mut Vec<i32>) -> usize + Send,
    >(
        mut wait_call: F,
    ) {
        const TIMEOUT: Duration = Duration::from_millis(50);
        const NUMBER_OF_ATTACHMENTS: usize = 7;

        let name = generate_file_path().file_name();
        let barrier_handle = BarrierHandle::new();
        let barrier = BarrierBuilder::new(2).create(&barrier_handle).unwrap();
        let counter = AtomicU64::new(0);
        let counter_old = AtomicU64::new(0);
        let mutex_handle = MutexHandle::new();
        let config = MutexBuilder::new()
            .create(
                generate_isolated_config::<<E as NamedConceptMgmt>::Configuration>(),
                &mutex_handle,
            )
            .unwrap();
        let clock_factory = Factory::new(&config.lock().unwrap());
        let clock = Arc::new(clock_factory.open_clock().unwrap());

        thread_scope(|s| {
            s.thread_builder().spawn(|| {
                let sut = <<Sut as Reactor>::Builder>::new()
                    .create(clock.clone())
                    .unwrap();
                let mut listeners = vec![];
                let mut guards = vec![];

                let listener = <E as Event>::ListenerBuilder::new(&name)
                    .config(&config.lock().unwrap())
                    .create(clock.clone())
                    .unwrap();
                listeners.push(listener);

                for _ in 0..NUMBER_OF_ATTACHMENTS {
                    let name = generate_file_path().file_name();
                    let listener = <E as Event>::ListenerBuilder::new(&name)
                        .config(&config.lock().unwrap())
                        .create(clock.clone())
                        .unwrap();
                    listeners.push(listener);
                }

                for listener in &listeners {
                    guards.push(sut.attach(listener));
                }

                barrier.wait();
                barrier.wait();
                let mut triggered_fds = vec![];
                let number_of_triggers = wait_call(&sut, &mut triggered_fds);
                assert_that!(number_of_triggers, eq 1);
                barrier.wait();

                let mut triggered_fds = vec![];
                let number_of_triggers = wait_call(&sut, &mut triggered_fds);
                assert_that!(number_of_triggers, eq 1);
                counter.fetch_add(1, Ordering::Relaxed);

                assert_that!(triggered_fds, len 1);
            })?;

            barrier.wait();
            let notifier = <E as Event>::NotifierBuilder::new(&name)
                .config(&config.lock().unwrap())
                .open()
                .unwrap();
            notifier.notify(EventId::new(0)).unwrap();
            barrier.wait();
            barrier.wait();

            nanosleep(TIMEOUT).unwrap();
            notifier.notify(EventId::new(1)).unwrap();

            Ok(())
        })
        .unwrap();

        assert_that!(counter_old.load(Ordering::Relaxed), eq 0);
    }

    #[conformance_test]
    pub fn timed_wait_blocks_until_triggered_with_many_attachments<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_blocks_until_triggered_with_many_attachments::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.timed_wait(
                    |fd| triggered_fds.push(unsafe { fd.native_handle() }),
                    INFINITE_TIMEOUT,
                )
                .unwrap()
            },
        );
    }

    #[conformance_test]
    pub fn blocking_wait_blocks_until_triggered_with_many_attachments<
        Sut: Reactor,
        C: Clock<E> + 'static,
        Factory: ClockFactory<C>,
    >() {
        wait_blocks_until_triggered_with_many_attachments::<Sut, C, Factory, _>(
            |sut: &Sut, triggered_fds| {
                sut.blocking_wait(|fd| triggered_fds.push(unsafe { fd.native_handle() }))
                    .unwrap()
            },
        );
    }
}
