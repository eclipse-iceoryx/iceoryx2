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

use iceoryx2_bb_testing_macros::conformance_tests;

#[allow(clippy::module_inception)]
#[conformance_tests]
pub mod waitset {
    use alloc::vec;
    use core::time::Duration;
    use iceoryx2::port::listener::Listener;
    use iceoryx2::port::notifier::Notifier;
    use iceoryx2::prelude::*;
    use iceoryx2::waitset::{WaitSetAttachmentError, WaitSetRunError};
    use iceoryx2_bb_posix::barrier::{BarrierBuilder, BarrierHandle};
    use iceoryx2_bb_posix::clock::{Time, nanosleep};
    use iceoryx2_bb_posix::mutex::Handle;
    use iceoryx2_bb_posix::system_configuration::SystemInfo;
    use iceoryx2_bb_posix::testing::generate_file_path;
    use iceoryx2_bb_posix::thread::thread_scope;
    use iceoryx2_bb_posix::unix_datagram_socket::{
        UnixDatagramReceiver, UnixDatagramSender, UnixDatagramSenderBuilder,
    };
    use iceoryx2_bb_posix::{
        file_descriptor_set::SynchronousMultiplexing,
        unix_datagram_socket::UnixDatagramReceiverBuilder,
    };
    use iceoryx2_bb_testing::watchdog::Watchdog;
    use iceoryx2_bb_testing::{assert_that, test_fail};
    use iceoryx2_bb_testing_macros::conformance_test;
    use iceoryx2_cal::event::Event;
    use iceoryx2_cal::trigger::{Activator, Observer, Trigger, TriggerBuilder};
    use iceoryx2_testing::*;

    const TIMEOUT: Duration = Duration::from_millis(100);

    fn create_event<S: Service>(node: &Node<S>) -> (Listener<S>, Notifier<S>) {
        let service_name = generate_service_name();
        let service = node
            .service_builder(&service_name)
            .event()
            .open_or_create()
            .unwrap();
        (
            service.listener_builder().create().unwrap(),
            service.notifier_builder().create().unwrap(),
        )
    }

    fn create_socket() -> (UnixDatagramReceiver, UnixDatagramSender) {
        let uds_name = generate_file_path();

        let receiver = UnixDatagramReceiverBuilder::new(&uds_name)
            .create()
            .unwrap();

        let sender = UnixDatagramSenderBuilder::new(&uds_name).create().unwrap();

        (receiver, sender)
    }

    #[conformance_test]
    pub fn calling_wait_and_process_once_on_empty_waitset_fails<S: Service>() {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();
        let result = sut.wait_and_process_once(|_| CallbackProgression::Continue);

        assert_that!(result.err(), eq Some(WaitSetRunError::NoAttachments));
    }

    #[conformance_test]
    pub fn attach_multiple_notifications_works<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        const LISTENER_LIMIT: usize = 16;
        const EXTERNAL_LIMIT: usize = 16;
        let test = Test::<S>::new();
        let node = test.create_node();

        let sut = node.waitset_builder().create().unwrap();
        let mut listeners = vec![];
        let mut sockets = vec![];
        let mut guards = vec![];

        for _ in 0..LISTENER_LIMIT {
            let (listener, _) = create_event::<S>(&node);
            listeners.push(listener);
        }

        for _ in 0..EXTERNAL_LIMIT {
            let (receiver, _) = create_socket();

            sockets.push(receiver);
        }

        assert_that!(sut.is_empty(), eq true);
        for (n, listener) in listeners.iter().enumerate() {
            assert_that!(sut.len(), eq n);
            guards.push(sut.attach_notification(listener).unwrap());
            assert_that!(sut.len(), eq n + 1);
            assert_that!(sut.is_empty(), eq false);
        }

        for (n, socket) in sockets.iter().enumerate() {
            assert_that!(sut.len(), eq n + listeners.len());
            guards.push(sut.attach_notification(socket).unwrap());
            assert_that!(sut.len(), eq n + 1 + listeners.len());
        }

        guards.clear();
        assert_that!(sut.is_empty(), eq true);
        assert_that!(sut.len(), eq 0);
    }

    #[conformance_test]
    pub fn attaching_same_notification_twice_fails<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener, _) = create_event::<S>(&node);
        let (receiver, _) = create_socket();

        let _guard = sut.attach_notification(&listener);
        assert_that!(sut.attach_notification(&listener).err(), eq Some(WaitSetAttachmentError::AlreadyAttached));

        let _guard = sut.attach_notification(&receiver);
        assert_that!(sut.attach_notification(&receiver).err(), eq Some(WaitSetAttachmentError::AlreadyAttached));
    }

    #[conformance_test]
    pub fn attaching_same_deadline_twice_fails<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener, _) = create_event::<S>(&node);
        let (receiver, _) = create_socket();

        let _guard = sut.attach_deadline(&listener, TIMEOUT);
        assert_that!(sut.attach_deadline(&listener, TIMEOUT).err(), eq Some(WaitSetAttachmentError::AlreadyAttached));

        let _guard = sut.attach_deadline(&receiver, TIMEOUT);
        assert_that!(sut.attach_deadline(&receiver, TIMEOUT).err(), eq Some(WaitSetAttachmentError::AlreadyAttached));
    }

    #[conformance_test]
    pub fn wait_and_process_once_lists_all_notifications<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener_1, notifier_1) = create_event::<S>(&node);
        let (listener_2, _notifier_2) = create_event::<S>(&node);
        let (receiver_1, sender_1) = create_socket();
        let (receiver_2, _sender_2) = create_socket();

        let listener_1_guard = sut.attach_notification(&listener_1).unwrap();
        let listener_2_guard = sut.attach_notification(&listener_2).unwrap();
        let receiver_1_guard = sut.attach_notification(&receiver_1).unwrap();
        let receiver_2_guard = sut.attach_notification(&receiver_2).unwrap();

        notifier_1.notify().unwrap();
        sender_1.try_send(b"bla").unwrap();

        let mut listener_1_triggered = false;
        let mut listener_2_triggered = false;
        let mut receiver_1_triggered = false;
        let mut receiver_2_triggered = false;

        sut.wait_and_process_once(|attachment_id| {
            if attachment_id.has_event_from(&listener_1_guard) {
                listener_1_triggered = true;
            } else if attachment_id.has_event_from(&listener_2_guard) {
                listener_2_triggered = true;
            } else if attachment_id.has_event_from(&receiver_1_guard) {
                receiver_1_triggered = true;
            } else if attachment_id.has_event_from(&receiver_2_guard) {
                receiver_2_triggered = true;
            } else {
                test_fail!("only attachments shall trigger");
            }

            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(listener_1_triggered, eq true);
        assert_that!(receiver_1_triggered, eq true);
    }

    #[conformance_test]
    pub fn wait_and_process_once_can_be_called_in_callback<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        const NUMBER_OF_LISTENERS: usize = 2;
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener_1, notifier_1) = create_event::<S>(&node);
        let (listener_2, notifier_2) = create_event::<S>(&node);
        let guard_1 = sut.attach_notification(&listener_1).unwrap();
        let guard_2 = sut.attach_notification(&listener_2).unwrap();
        notifier_1.notify().unwrap();
        notifier_2.notify().unwrap();

        let mut outer_events = vec![];
        sut.wait_and_process_once(|attachment_id| {
            let mut nested_events = vec![];
            sut.wait_and_process_once(|attachment_id| {
                nested_events.push(attachment_id);
                CallbackProgression::Continue
            })
            .unwrap();

            assert_that!(nested_events, len NUMBER_OF_LISTENERS);
            assert_that!(nested_events, contains WaitSetAttachmentId::from_guard(&guard_1));
            assert_that!(nested_events, contains WaitSetAttachmentId::from_guard(&guard_2));

            outer_events.push(attachment_id);
            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(outer_events, len NUMBER_OF_LISTENERS);
        assert_that!(outer_events, contains WaitSetAttachmentId::from_guard(&guard_1));
        assert_that!(outer_events, contains WaitSetAttachmentId::from_guard(&guard_2));
    }

    #[conformance_test]
    pub fn wait_and_process_once_with_tick_interval_blocks_for_at_least_timeout<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener, _) = create_event::<S>(&node);
        let _guard = sut.attach_notification(&listener);
        let tick_guard = sut.attach_interval(TIMEOUT).unwrap();

        let mut callback_called = false;
        let start = Time::now().unwrap();
        sut.wait_and_process_once(|id| {
            callback_called = true;
            assert_that!(id.has_event_from(&tick_guard), eq true);
            assert_that!(id.has_missed_deadline(&tick_guard), eq false);
            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(callback_called, eq true);
        assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);
    }

    #[conformance_test]
    pub fn wait_and_process_once_with_deadline_blocks_for_at_least_timeout<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener, _) = create_event::<S>(&node);
        let guard = sut.attach_deadline(&listener, TIMEOUT).unwrap();

        let start = Time::now().unwrap();
        sut.wait_and_process_once(|id| {
            assert_that!(id.has_missed_deadline(&guard), eq true);
            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);
    }

    #[conformance_test]
    pub fn wait_and_process_once_does_not_block_longer_than_provided_timeout<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let _watchdog = Watchdog::new();
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let _tick_guard = sut.attach_interval(Duration::MAX).unwrap();

        let mut callback_called = false;
        let start = Time::now().unwrap();
        sut.wait_and_process_once_with_timeout(
            |_| {
                callback_called = true;
                CallbackProgression::Continue
            },
            TIMEOUT,
        )
        .unwrap();

        assert_that!(callback_called, eq false);
        assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);
    }

    #[conformance_test]
    pub fn wait_and_process_once_with_timeout_blocks_at_each_invocation<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new_with_custom_watchdog(Watchdog::new_with_timeout(TIMEOUT * 40));
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener, _) = create_event::<S>(&node);
        let _listener_guard = sut.attach_notification(&listener).unwrap();

        for _ in 0..3 {
            let mut callback_called = false;
            let start = Time::now().unwrap();
            sut.wait_and_process_once_with_timeout(
                |_| {
                    callback_called = true;
                    CallbackProgression::Continue
                },
                TIMEOUT,
            )
            .unwrap();

            assert_that!(callback_called, eq false);
            assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);
        }
    }

    #[conformance_test]
    pub fn wait_and_process_once_with_timeout_blocks_after_consumed_event_with_multiple_listeners<
        S: Service,
    >()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new_with_custom_watchdog(Watchdog::new_with_timeout(TIMEOUT * 40));
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener_1, notifier_1) = create_event::<S>(&node);
        let (listener_2, _notifier_2) = create_event::<S>(&node);

        let guard_1 = sut.attach_notification(&listener_1).unwrap();
        let _guard_2 = sut.attach_notification(&listener_2).unwrap();

        notifier_1.notify().unwrap();

        // the pending event is delivered and consumed here, therefore this call
        // is allowed to return before the timeout has passed
        let mut event_was_delivered = false;
        sut.wait_and_process_once_with_timeout(
            |attachment_id| {
                if attachment_id.has_event_from(&guard_1) {
                    listener_1.try_wait(|_| {}).unwrap();
                    event_was_delivered = true;
                }
                CallbackProgression::Continue
            },
            TIMEOUT,
        )
        .unwrap();

        assert_that!(event_was_delivered, eq true);

        // with the event consumed, every further call must block for the full
        // timeout again instead of returning immediately
        for _ in 0..3 {
            let mut callback_called = false;
            let start = Time::now().unwrap();
            sut.wait_and_process_once_with_timeout(
                |_| {
                    callback_called = true;
                    CallbackProgression::Continue
                },
                TIMEOUT,
            )
            .unwrap();

            assert_that!(callback_called, eq false);
            assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);
        }
    }

    #[conformance_test]
    pub fn wait_and_process_once_does_block_until_interval_when_user_timeout_is_larger<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let _tick_guard = sut.attach_interval(TIMEOUT).unwrap();

        let mut callback_called = false;
        let start = Time::now().unwrap();
        sut.wait_and_process_once(|_| {
            callback_called = true;
            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(callback_called, eq true);
        assert_that!(start.elapsed().unwrap(), time_at_least TIMEOUT);
    }

    #[conformance_test]
    pub fn wait_and_process_once_lists_all_deadlines<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener_1, notifier_1) = create_event::<S>(&node);
        let (listener_2, _notifier_2) = create_event::<S>(&node);
        let (receiver_1, sender_1) = create_socket();
        let (receiver_2, _sender_2) = create_socket();

        let listener_1_guard = sut.attach_deadline(&listener_1, TIMEOUT * 1000).unwrap();
        let listener_2_guard = sut
            .attach_deadline(&listener_2, Duration::from_nanos(1))
            .unwrap();
        let receiver_1_guard = sut.attach_deadline(&receiver_1, TIMEOUT * 1000).unwrap();
        let receiver_2_guard = sut
            .attach_deadline(&receiver_2, Duration::from_nanos(1))
            .unwrap();

        nanosleep(TIMEOUT).unwrap();

        notifier_1.notify().unwrap();
        sender_1.try_send(b"bla").unwrap();

        let mut listener_1_triggered = false;
        let mut listener_2_triggered = false;
        let mut receiver_1_triggered = false;
        let mut receiver_2_triggered = false;

        sut.wait_and_process_once(|attachment_id| {
            if attachment_id.has_event_from(&listener_1_guard) {
                listener_1_triggered = true;
            } else if attachment_id.has_missed_deadline(&listener_2_guard) {
                listener_2_triggered = true;
            } else if attachment_id.has_event_from(&receiver_1_guard) {
                receiver_1_triggered = true;
            } else if attachment_id.has_missed_deadline(&receiver_2_guard) {
                receiver_2_triggered = true;
            } else {
                test_fail!("only attachments shall trigger");
            }

            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(listener_1_triggered, eq true);
        assert_that!(listener_2_triggered, eq true);
        assert_that!(receiver_1_triggered, eq true);
        assert_that!(receiver_2_triggered, eq true);
    }

    #[conformance_test]
    pub fn wait_and_process_once_lists_all_ticks<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let tick_1_guard = sut.attach_interval(Duration::from_nanos(1)).unwrap();
        let tick_2_guard = sut.attach_interval(Duration::from_nanos(1)).unwrap();
        let tick_3_guard = sut.attach_interval(TIMEOUT * 1000).unwrap();
        let tick_4_guard = sut.attach_interval(TIMEOUT * 1000).unwrap();

        nanosleep(TIMEOUT).unwrap();

        let mut tick_1_triggered = false;
        let mut tick_2_triggered = false;
        let mut tick_3_triggered = false;
        let mut tick_4_triggered = false;

        sut.wait_and_process_once(|attachment_id| {
            if attachment_id.has_event_from(&tick_1_guard) {
                tick_1_triggered = true;
            } else if attachment_id.has_event_from(&tick_2_guard) {
                tick_2_triggered = true;
            } else if attachment_id.has_event_from(&tick_3_guard) {
                tick_3_triggered = true;
            } else if attachment_id.has_event_from(&tick_4_guard) {
                tick_4_triggered = true;
            } else {
                test_fail!("only attachments shall trigger");
            }

            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(tick_1_triggered, eq true);
        assert_that!(tick_2_triggered, eq true);
        assert_that!(tick_3_triggered, eq false);
        assert_that!(tick_4_triggered, eq false);
    }

    #[conformance_test]
    pub fn wait_and_process_stops_when_requested<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let _tick_1_guard = sut.attach_interval(Duration::from_nanos(1)).unwrap();
        let _tick_2_guard = sut.attach_interval(Duration::from_nanos(1)).unwrap();
        let _tick_3_guard = sut.attach_interval(TIMEOUT * 1000).unwrap();
        let _tick_4_guard = sut.attach_interval(TIMEOUT * 1000).unwrap();

        nanosleep(TIMEOUT).unwrap();

        let mut counter = 0;

        sut.wait_and_process(|_| {
            counter += 1;
            CallbackProgression::Stop
        })
        .unwrap();

        assert_that!(counter, eq 1);
    }

    #[conformance_test]
    pub fn wait_and_process_once_lists_mixed<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener_1, notifier_1) = create_event::<S>(&node);
        let (listener_2, _notifier_2) = create_event::<S>(&node);
        let (listener_3, notifier_3) = create_event::<S>(&node);
        let (listener_4, _notifier_4) = create_event::<S>(&node);

        let tick_1_guard = sut.attach_interval(Duration::from_nanos(1)).unwrap();
        let tick_2_guard = sut.attach_interval(TIMEOUT * 1000).unwrap();
        let notification_1_guard = sut.attach_notification(&listener_1).unwrap();
        let notification_2_guard = sut.attach_notification(&listener_2).unwrap();
        let deadline_1_guard = sut.attach_deadline(&listener_3, TIMEOUT * 1000).unwrap();
        let deadline_2_guard = sut
            .attach_deadline(&listener_4, Duration::from_nanos(1))
            .unwrap();

        nanosleep(TIMEOUT).unwrap();

        notifier_1.notify().unwrap();
        notifier_3.notify().unwrap();

        let mut tick_1_triggered = false;
        let mut tick_2_triggered = false;
        let mut notification_1_triggered = false;
        let mut notification_2_triggered = false;
        let mut deadline_1_triggered = false;
        let mut deadline_2_triggered = false;
        let mut deadline_1_missed = false;
        let mut deadline_2_missed = false;

        sut.wait_and_process_once(|attachment_id| {
            if attachment_id.has_event_from(&tick_1_guard) {
                tick_1_triggered = true;
            } else if attachment_id.has_event_from(&tick_2_guard) {
                tick_2_triggered = true;
            } else if attachment_id.has_event_from(&notification_1_guard) {
                notification_1_triggered = true;
            } else if attachment_id.has_event_from(&notification_2_guard) {
                notification_2_triggered = true;
            } else if attachment_id.has_event_from(&deadline_1_guard) {
                deadline_1_triggered = true;
            } else if attachment_id.has_event_from(&deadline_2_guard) {
                deadline_2_triggered = true;
            } else if attachment_id.has_missed_deadline(&deadline_1_guard) {
                deadline_1_missed = true;
            } else if attachment_id.has_missed_deadline(&deadline_2_guard) {
                deadline_2_missed = true;
            } else {
                test_fail!("only attachments shall trigger");
            }

            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(tick_1_triggered, eq true);
        assert_that!(tick_2_triggered, eq false);
        assert_that!(notification_1_triggered, eq true);
        assert_that!(notification_2_triggered, eq false);
        assert_that!(deadline_1_triggered, eq true);
        assert_that!(deadline_2_triggered, eq false);
        assert_that!(deadline_1_missed, eq false);
        assert_that!(deadline_2_missed, eq true);
    }

    #[conformance_test]
    pub fn missed_deadline_and_then_notify_is_not_reported<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let (listener_1, notifier_1) = create_event::<S>(&node);

        let deadline_1_guard = sut.attach_deadline(&listener_1, TIMEOUT).unwrap();

        nanosleep(TIMEOUT + TIMEOUT / 10).unwrap();
        notifier_1.notify().unwrap();

        // first we get informed by the waitset that we missed a deadline
        let mut missed_deadline = false;
        let mut received_event = false;

        sut.wait_and_process_once(|attachment_id| {
            if attachment_id.has_event_from(&deadline_1_guard) {
                received_event = true;
            } else if attachment_id.has_missed_deadline(&deadline_1_guard) {
                missed_deadline = true;
            } else {
                test_fail!("only attachments shall trigger");
            }

            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(missed_deadline, eq false);
        assert_that!(received_event, eq true);
    }

    #[conformance_test]
    pub fn after_missed_deadline_is_reported_the_waitset_waits_again<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        let _interval_guard = sut.attach_interval(TIMEOUT).unwrap();
        let now = Time::now().unwrap();

        sut.wait_and_process_once(|_| CallbackProgression::Continue)
            .unwrap();

        assert_that!(now.elapsed().unwrap(), time_at_least TIMEOUT);
        let now = Time::now().unwrap();

        sut.wait_and_process_once(|_| CallbackProgression::Continue)
            .unwrap();

        assert_that!(now.elapsed().unwrap(), time_at_least TIMEOUT / 2);
    }

    #[conformance_test]
    pub fn signal_handling_mechanism_can_be_configured<S: Service>() {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut_1 = node
            .waitset_builder()
            .signal_handling_mode(SignalHandlingMode::Disabled)
            .create()
            .unwrap();

        let sut_2 = node
            .waitset_builder()
            .signal_handling_mode(SignalHandlingMode::HandleTerminationRequests)
            .create()
            .unwrap();

        assert_that!(sut_1.signal_handling_mode(), eq SignalHandlingMode::Disabled);
        assert_that!(sut_2.signal_handling_mode(), eq SignalHandlingMode::HandleTerminationRequests);
    }

    #[conformance_test]
    pub fn by_default_termination_signals_are_handled<S: Service>() {
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();

        assert_that!(sut.signal_handling_mode(), eq SignalHandlingMode::HandleTerminationRequests);
    }

    #[conformance_test]
    pub fn listener_does_not_deadlock_with_concurrent_notify_usage<S: Service>()
    where
        <S::Event as Event>::Listener: SynchronousMultiplexing,
    {
        let _watchdog = Watchdog::new();
        let number_of_threads = SystemInfo::NumberOfCpuCores.value().min(2);
        const NUMBER_OF_NOTIFICATIONS: usize = 10000;
        let test = Test::<S>::new();
        let node = test.create_node();
        let sut = node.waitset_builder().create().unwrap();
        let handle = BarrierHandle::new();
        let barrier = BarrierBuilder::new(number_of_threads as u32 + 1)
            .create(&handle)
            .unwrap();

        let service_name = generate_service_name();
        let service = node
            .service_builder(&service_name)
            .event()
            .max_notifiers(number_of_threads)
            .open_or_create()
            .unwrap();

        let mut event_counts = 0;

        thread_scope(|t| {
            for _ in 0..number_of_threads {
                t.thread_builder()
                    .spawn(|| {
                        let notifier = service.notifier_builder().create().unwrap();
                        barrier.wait();

                        for _ in 0..NUMBER_OF_NOTIFICATIONS {
                            notifier.notify().unwrap();
                        }
                    })
                    .unwrap();
            }

            let listener = service.listener_builder().create().unwrap();
            let attachment = sut.attach_notification(&listener).unwrap();

            barrier.wait();

            while event_counts != NUMBER_OF_NOTIFICATIONS * number_of_threads {
                sut.wait_and_process_once(|trigger| {
                    if trigger.has_event_from(&attachment) {
                        listener
                            .try_wait(|event| {
                                event_counts += event.count as usize;
                            })
                            .unwrap();
                    }
                    CallbackProgression::Continue
                })
                .unwrap();
            }

            Ok(())
        })
        .unwrap();
    }

    #[conformance_test]
    pub fn local_trigger_of_the_service_variant_wakes_up_the_waitset<S: Service>() {
        let test = Test::<S>::new();
        let node = test.create_node();
        let (activator, observer) = <S::LocalTrigger as Trigger>::Builder::new()
            .create()
            .unwrap();
        let sut = node.waitset_builder().create().unwrap();
        let guard = sut.attach_notification(&observer).unwrap();

        activator.activate().unwrap();

        let mut woken_up_by_trigger = false;
        sut.wait_and_process_once(|attachment_id| {
            woken_up_by_trigger = attachment_id.has_event_from(&guard);
            CallbackProgression::Continue
        })
        .unwrap();

        assert_that!(woken_up_by_trigger, eq true);
        assert_that!(observer.reset(), eq Ok(true));
    }
}
