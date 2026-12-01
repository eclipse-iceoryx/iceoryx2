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

//! Explores all interleavings of the [`FixedSizeIndexQueue`] with loom. Run with
//! `RUSTFLAGS="--cfg loom" cargo test -p iceoryx2-bb-lock-free --release --test spsc_index_queue_loom_tests`

#![cfg(loom)]

extern crate iceoryx2_bb_loggers;

use iceoryx2_bb_lock_free::spsc::index_queue::*;
use iceoryx2_bb_testing::assert_that;
use loom::sync::Arc;
use loom::thread;

#[test]
fn pop_receives_value_pushed_by_another_thread() {
    loom::model(|| {
        let queue = Arc::new(FixedSizeIndexQueue::<2>::new());

        let producer_queue = Arc::clone(&queue);
        let producer = thread::spawn(move || {
            let mut producer = producer_queue.acquire_producer().unwrap();
            assert_that!(producer.push(42), eq true);
        });

        let mut consumer = queue.acquire_consumer().unwrap();
        let value = loop {
            match consumer.pop() {
                Some(v) => break v,
                None => thread::yield_now(),
            }
        };
        assert_that!(value, eq 42);

        producer.join().unwrap();
    });
}

#[test]
fn values_are_received_in_order_without_loss_when_the_queue_runs_full() {
    const CAPACITY: usize = 2;
    // more values than the capacity, so that the producer hits a full queue
    const NUMBER_OF_VALUES: u64 = CAPACITY as u64 + 1;

    loom::model(|| {
        let queue = Arc::new(FixedSizeIndexQueue::<CAPACITY>::new());

        let producer_queue = Arc::clone(&queue);
        let producer = thread::spawn(move || {
            let mut producer = producer_queue.acquire_producer().unwrap();
            for value in 1..=NUMBER_OF_VALUES {
                // a full queue is expected, retry until the consumer made space
                while !producer.push(value) {
                    thread::yield_now();
                }
            }
        });

        let mut consumer = queue.acquire_consumer().unwrap();
        let mut expected = 1;
        while expected <= NUMBER_OF_VALUES {
            match consumer.pop() {
                Some(value) => {
                    assert_that!(value, eq expected);
                    expected += 1;
                }
                None => thread::yield_now(),
            }
        }

        producer.join().unwrap();
        assert_that!(queue.is_empty(), eq true);
    });
}
