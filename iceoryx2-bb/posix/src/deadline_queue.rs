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

//! # Example
//!
//! ```no_run
//! # extern crate iceoryx2_bb_loggers;
//!
//! use iceoryx2_bb_posix::clock::*;
//! use iceoryx2_bb_posix::deadline_queue::*;
//! use core::time::Duration;
//!
//! let deadline_queue = DeadlineQueue::new(Time::now().unwrap().time_point());
//!
//! // the DeadlineQueue waits on the following time points
//! // 4 5 8 9 10 12 15 16 18
//!
//! let guard_1 = deadline_queue
//!     .add_deadline_interval(Duration::from_secs(4), Time::now().unwrap().time_point());
//! let guard_2 = deadline_queue
//!     .add_deadline_interval(Duration::from_secs(5), Time::now().unwrap().time_point());
//! let guard_3 = deadline_queue
//!     .add_deadline_interval(Duration::from_secs(9), Time::now().unwrap().time_point());
//!
//! std::thread::sleep(
//!     deadline_queue
//!         .duration_until_next_deadline(Time::now().unwrap().time_point())
//! );
//!
//! // contains all the deadlines where the deadline was hit
//! let mut missed_deadlines = vec![];
//! deadline_queue.missed_deadlines(
//!     Time::now().unwrap().time_point(),
//!     |deadline_queue_index| {
//!         missed_deadlines.push(deadline_queue_index);
//!         CallbackProgression::Continue
//!     }
//! );
//! ```

use core::{fmt::Debug, time::Duration};

use alloc::vec;
use alloc::vec::Vec;

pub use iceoryx2_bb_elementary::CallbackProgression;

use iceoryx2_bb_concurrency::atomic::AtomicU64;
use iceoryx2_bb_concurrency::atomic::Ordering;
use iceoryx2_bb_concurrency::cell::RefCell;
use iceoryx2_bb_si_units::TimePoint;

/// Represents an index to identify an added deadline_queue with [`DeadlineQueue::add_deadline_interval()`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeadlineQueueIndex(u64);

pub trait DeadlineQueueGuardable: Debug {}

/// Represents the RAII guard of [`DeadlineQueue`] and is returned by [`DeadlineQueue::add_deadline_interval()`].
/// As soon as it goes out of scope it removes the attached cyclic deadline from [`DeadlineQueue`].
#[derive(Debug)]
pub struct DeadlineQueueGuard<'deadline_queue> {
    deadline_queue: &'deadline_queue DeadlineQueue,
    index: DeadlineQueueIndex,
}

impl DeadlineQueueGuardable for DeadlineQueueGuard<'_> {}

impl DeadlineQueueGuard<'_> {
    /// Returns the underlying [`DeadlineQueueIndex`] of the attachment.
    pub fn index(&self) -> DeadlineQueueIndex {
        self.index
    }

    /// Resets the attached deadline_queue and wait again the full time.
    pub fn reset(&self, now: TimePoint) {
        self.deadline_queue.reset(self.index, now);
    }
}

impl Drop for DeadlineQueueGuard<'_> {
    fn drop(&mut self) {
        self.deadline_queue.remove(self.index.0);
    }
}

#[derive(Debug)]
struct Attachment {
    index: u64,
    period: u128,
    start_time: u128,
}

impl Attachment {
    fn new(index: u64, period: u128, now: TimePoint) -> Self {
        let start_time = now.as_nanos();

        Self {
            index,
            period,
            start_time,
        }
    }

    fn reset(&mut self, now: TimePoint) {
        self.start_time = now.as_nanos();
    }
}

/// The [`DeadlineQueue`] allows the user to attach multiple periodic deadline_queues with
/// [`DeadlineQueue::add_deadline_interval()`], to wait on them by acquiring the waiting time to the next deadline_queue
/// with [`DeadlineQueue::duration_until_next_deadline()`] and to acquire all missed deadline_queues via
/// [`DeadlineQueue::missed_deadlines()`].
#[derive(Debug)]
pub struct DeadlineQueue {
    attachments: RefCell<Vec<Attachment>>,
    id_count: AtomicU64,
    previous_iteration: RefCell<u128>,
}

impl DeadlineQueue {
    /// Creates a new [`DeadlineQueue`].
    pub fn new(now: TimePoint) -> Self {
        let start_time = now.as_nanos();
        Self {
            attachments: RefCell::new(vec![]),
            id_count: AtomicU64::new(0),
            previous_iteration: RefCell::new(start_time),
        }
    }

    /// Returns the number of attachments.
    pub fn len(&self) -> usize {
        self.attachments.borrow().len()
    }

    /// Returns true if the deadline queue does not contain any attachments.
    pub fn is_empty(&self) -> bool {
        self.attachments.borrow().is_empty()
    }

    /// Adds a cyclic deadline to the [`DeadlineQueue`] and returns an [`DeadlineQueueGuard`] to
    /// identify the attachment uniquely.
    /// [`DeadlineQueue::duration_until_next_deadline()`] will schedule the timings in a way that the
    /// attached deadline is considered cyclicly.
    pub fn add_deadline_interval(
        &self,
        deadline: Duration,
        now: TimePoint,
    ) -> DeadlineQueueGuard<'_> {
        let current_idx = self.id_count.load(Ordering::Relaxed);
        self.attachments
            .borrow_mut()
            .push(Attachment::new(current_idx, deadline.as_nanos(), now));
        self.id_count.fetch_add(1, Ordering::Relaxed);

        DeadlineQueueGuard {
            deadline_queue: self,
            index: DeadlineQueueIndex(current_idx),
        }
    }

    fn remove(&self, index: u64) {
        let mut index_to_remove = None;
        for (n, attachment) in self.attachments.borrow().iter().enumerate() {
            if attachment.index == index {
                index_to_remove = Some(n);
                break;
            }
        }

        if let Some(n) = index_to_remove {
            self.attachments.borrow_mut().remove(n);
        }
    }

    /// Resets the attached deadline_queue and wait again the full time.
    pub fn reset(&self, index: DeadlineQueueIndex, now: TimePoint) {
        for attachment in &mut *self.attachments.borrow_mut() {
            if attachment.index == index.0 {
                attachment.reset(now);
                break;
            }
        }
    }

    /// Returns the waiting duration until the next deadline is reached. If there have been
    /// already deadlines missed it returns a duration of zero.
    pub fn duration_until_next_deadline(&self, now: TimePoint) -> Duration {
        if self.is_empty() {
            return Duration::MAX;
        }

        let now = now.as_nanos();
        let mut has_missed_deadline = false;
        self.handle_missed_deadlines(now, |_| {
            has_missed_deadline = true;
            CallbackProgression::Stop
        });

        if has_missed_deadline {
            return Duration::ZERO;
        }

        // must be set after the return caused by a missed deadline, otherwise the user is unable
        // to acquire the missed deadline
        *self.previous_iteration.borrow_mut() = now;

        let mut min_time = u128::MAX;
        for attachment in &*self.attachments.borrow() {
            min_time =
                min_time.min(attachment.period - (now - attachment.start_time) % attachment.period);
        }

        Duration::from_nanos(min_time as _)
    }

    fn handle_missed_deadlines<F: FnMut(DeadlineQueueIndex) -> CallbackProgression>(
        &self,
        now: u128,
        mut call: F,
    ) {
        let last = *self.previous_iteration.borrow();

        for attachment in &*self.attachments.borrow() {
            let duration_until_last = last.max(attachment.start_time) - attachment.start_time;
            let duration_until_now = now - attachment.start_time;
            match attachment.period {
                0 => {
                    if matches!(
                        call(DeadlineQueueIndex(attachment.index)),
                        CallbackProgression::Stop
                    ) {
                        return;
                    }
                }
                _ => {
                    let last = duration_until_last / attachment.period;
                    let current = duration_until_now / attachment.period;

                    if last < current
                        && matches!(
                            call(DeadlineQueueIndex(attachment.index)),
                            CallbackProgression::Stop
                        )
                    {
                        return;
                    }
                }
            }
        }
    }

    /// Iterates over all missed deadlines and calls the provided callback for each of them
    /// and provide the [`DeadlineQueueIndex`] to identify them.
    pub fn missed_deadlines<F: FnMut(DeadlineQueueIndex) -> CallbackProgression>(
        &self,
        now: TimePoint,
        mut call: F,
    ) {
        let now = now.as_nanos();
        self.handle_missed_deadlines(now, |idx| -> CallbackProgression { call(idx) });
        *self.previous_iteration.borrow_mut() = now;
    }
}
