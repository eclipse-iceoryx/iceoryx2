// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache Software License 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0, or the MIT license which is available at
// https://opensource.org/licenses/MIT.
//
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Models concurrent pushes and pops of the [`FixedSizeSafelyOverflowingIndexQueue`].
//! Run with `just verify sdk loom`.

#![cfg(loom)]

extern crate iceoryx2_bb_loggers;

use iceoryx2_bb_lock_free::spsc::safely_overflowing_index_queue::FixedSizeSafelyOverflowingIndexQueue;
use iceoryx2_bb_testing::assert_that;
use loom::sync::Arc;
use loom::thread;

#[test]
fn values_are_received_in_order_when_the_queue_has_space() {
    loom::model(|| {
        let queue = Arc::new(FixedSizeSafelyOverflowingIndexQueue::<2>::new());

        let producer_queue = Arc::clone(&queue);
        let producer = thread::spawn(move || {
            let mut producer = producer_queue.acquire_producer().unwrap();
            assert_that!(producer.push(1), is_none);
            assert_that!(producer.push(2), is_none);
        });

        let mut consumer = queue.acquire_consumer().unwrap();
        for expected in 1..=2 {
            let value = loop {
                match consumer.pop() {
                    Some(value) => break value,
                    None => thread::yield_now(),
                }
            };
            assert_that!(value, eq expected);
        }

        producer.join().unwrap();
        assert_that!(consumer.pop(), is_none);
    });
}

#[test]
fn oldest_value_is_popped_or_returned_to_producer_when_full() {
    loom::model(|| {
        let queue = Arc::new(FixedSizeSafelyOverflowingIndexQueue::<2>::new());
        let mut consumer = queue.acquire_consumer().unwrap();

        {
            let mut producer = queue.acquire_producer().unwrap();
            // Advance both positions so the concurrent push wraps to the first slot.
            assert_that!(producer.push(0), is_none);
            assert_that!(consumer.pop(), eq Some(0));

            assert_that!(producer.push(1), is_none);
            assert_that!(producer.push(2), is_none);
        }

        let producer_queue = Arc::clone(&queue);
        let producer = thread::spawn(move || {
            let mut producer = producer_queue.acquire_producer().unwrap();
            producer.push(3)
        });

        let popped = consumer.pop();
        let evicted = producer.join().unwrap();

        // The producer and consumer compete for value 1.
        if let Some(evicted) = evicted {
            assert_that!(evicted, eq 1);
            assert_that!(popped, eq Some(2));
        } else {
            assert_that!(popped, eq Some(1));
            assert_that!(consumer.pop(), eq Some(2));
        }

        assert_that!(consumer.pop(), eq Some(3));
        assert_that!(consumer.pop(), is_none);
    });
}
