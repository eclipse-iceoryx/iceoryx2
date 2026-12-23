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

use alloc::boxed::Box;

use iceoryx2_bb_concurrency::cell::UnsafeCell;
use iceoryx2_bb_container::vector::polymorphic_vec::*;
use iceoryx2_bb_elementary_traits::allocator::AllocationError;
use iceoryx2_bb_testing::lifetime_tracker::LifetimeTracker;
use iceoryx2_bb_testing::{allocator::Allocator, assert_that};
use iceoryx2_bb_testing_macros::requires_std;
use iceoryx2_bb_testing_macros::test;

const SUT_CAPACITY: usize = 10;
struct Test {
    allocator: UnsafeCell<Option<Box<Allocator>>>,
}

impl Test {
    fn new() -> Self {
        Self {
            allocator: UnsafeCell::new(None),
        }
    }

    fn allocator(&self) -> &Allocator {
        unsafe {
            if (*self.allocator.get()).is_none() {
                *self.allocator.get() = Some(Box::new(Allocator::new()))
            }
        };

        unsafe { (*self.allocator.get()).as_ref().unwrap() }
    }

    fn create_sut<'a>(
        &'a self,
        capacity: usize,
    ) -> Result<PolymorphicVec<'a, LifetimeTracker, Allocator>, AllocationError> {
        PolymorphicVec::new(self.allocator(), capacity)
    }
}

#[test]
pub fn try_clone_clones_empty_vec() {
    let test = Test::new();
    let sut = test.create_sut(3).unwrap();
    let sut_clone = sut.try_clone().unwrap();

    assert_that!(sut, eq sut_clone);
    assert_that!(sut.len(), eq 0);
    assert_that!(sut_clone.len(), eq 0);
}

#[test]
pub fn try_clone_clones_filled_vec() {
    let test = Test::new();
    let mut sut = test.create_sut(3).unwrap();

    for n in 0..3 {
        assert_that!(sut.push(LifetimeTracker::new_with_value(n + 2)), is_ok);
    }

    let sut_clone = sut.try_clone().unwrap();

    assert_that!(sut.len(), eq 3);
    assert_that!(sut_clone.len(), eq 3);

    for n in 0..3 {
        assert_that!(sut[n].value, eq n + 2);
        assert_that!(sut_clone[n].value, eq n + 2);
    }
}

#[test]
pub fn two_vectors_with_same_content_are_equal() {
    use iceoryx2_bb_testing::lifetime_tracker::LifetimeTracker;

    let test = Test::new();
    let mut sut1 = test.create_sut(4).unwrap();

    for n in 0..4 {
        assert_that!(sut1.push(LifetimeTracker::new_with_value(4 * n + 2)), is_ok);
    }
    let sut2 = sut1.try_clone().unwrap();

    assert_that!(sut1, eq sut2);
}

#[test]
pub fn two_vectors_with_different_content_are_not_equal() {
    use iceoryx2_bb_testing::lifetime_tracker::LifetimeTracker;

    let test = Test::new();
    let mut sut1 = test.create_sut(4).unwrap();

    for n in 0..4 {
        assert_that!(sut1.push(LifetimeTracker::new_with_value(4 * n + 2)), is_ok);
    }
    let mut sut2 = sut1.try_clone().unwrap();

    sut2[2] = LifetimeTracker::new_with_value(0);

    assert_that!(sut1, ne sut2);
}

#[test]
pub fn two_vectors_with_different_len_are_not_equal() {
    use iceoryx2_bb_testing::lifetime_tracker::LifetimeTracker;

    let test = Test::new();
    let mut sut1 = test.create_sut(4).unwrap();

    for n in 0..4 {
        assert_that!(sut1.push(LifetimeTracker::new_with_value(4 * n + 2)), is_ok);
    }
    let mut sut2 = sut1.try_clone().unwrap();
    sut2.pop();

    assert_that!(sut1, ne sut2);
}

#[test]
pub fn from_fn_initializes_vector() {
    use iceoryx2_bb_testing::lifetime_tracker::LifetimeTracker;

    let test = Test::new();
    let mut counter = 0;
    let sut = PolymorphicVec::from_fn(test.allocator(), SUT_CAPACITY, |n| {
        counter += 1;
        LifetimeTracker::new_with_value(n)
    })
    .unwrap();

    assert_that!(counter, eq SUT_CAPACITY);
    assert_that!(sut.len(), eq SUT_CAPACITY);

    for n in 0..SUT_CAPACITY {
        assert_that!(sut[n].value, eq n);
    }
}

#[test]
#[requires_std]
pub fn panic_in_elements_drop_does_not_cause_double_free() {
    use iceoryx2_bb_concurrency::atomic::{AtomicBool, Ordering};

    static DROPPED: AtomicBool = AtomicBool::new(false);
    enum Elem {
        PanicsOnce,
        Owned(Box<u32>),
    }
    impl Drop for Elem {
        fn drop(&mut self) {
            if let Elem::PanicsOnce = self
                && !DROPPED.swap(true, Ordering::SeqCst)
            {
                std::panic!("elem dropped");
            }
        }
    }

    let allocator = Allocator::new();
    const SUT_CAPACITY: usize = 10;
    let mut sut = PolymorphicVec::<Elem, Allocator>::new(&allocator, SUT_CAPACITY).unwrap();
    assert_that!(sut.push(Elem::Owned(Box::new(4532))), is_ok);
    assert_that!(sut.push(Elem::PanicsOnce), is_ok);
    assert_that!(sut.push(Elem::Owned(Box::new(2315))), is_ok);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sut.truncate(0);
    }));
    assert_that!(sut.len(), eq 1);
}
