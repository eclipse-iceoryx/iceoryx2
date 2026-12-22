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

//! Models ownership and reuse of indices in [`UniqueIndexSet`].
//! Run with `just verify sdk loom`.

#![cfg(loom)]

extern crate iceoryx2_bb_loggers;

use core::{mem::MaybeUninit, ptr::NonNull};

use iceoryx2_bb_concurrency::atomic::{AtomicUsize, Ordering};
use iceoryx2_bb_elementary::bump_allocator::BumpAllocator;
use iceoryx2_bb_elementary_traits::relocatable_container::RelocatableContainer;
use iceoryx2_bb_lock_free::mpmc::unique_index_set::{FixedSizeUniqueIndexSet, UniqueIndexSet};
use iceoryx2_bb_lock_free::mpmc::unique_index_set_enums::{
    ReleaseMode, ReleaseState, UniqueIndexSetAcquireFailure,
};
use iceoryx2_bb_testing::assert_that;
use loom::sync::Arc;
use loom::thread;

#[test]
fn relocatable_set_initializes_atomic_free_list() {
    loom::model(|| {
        const CAPACITY: usize = 2;
        const STORAGE_SIZE: usize = UniqueIndexSet::const_memory_size(CAPACITY);

        #[repr(C)]
        struct Region {
            set: UniqueIndexSet,
            storage: [MaybeUninit<u8>; STORAGE_SIZE],
        }

        let mut region = Region {
            // SAFETY: The set is initialized below before use.
            set: unsafe { UniqueIndexSet::new_uninit(CAPACITY) },
            storage: [MaybeUninit::uninit(); STORAGE_SIZE],
        };
        let allocator =
            unsafe { BumpAllocator::new(NonNull::from(&mut region.storage).cast(), STORAGE_SIZE) };
        // SAFETY: The allocator points into the same region as the set and has room for its free list.
        unsafe { region.set.init(&allocator).unwrap() };

        // SAFETY: The set is initialized and its backing storage stays live until both indices drop.
        let (first, second) =
            unsafe { (region.set.acquire().unwrap(), region.set.acquire().unwrap()) };
        assert_that!(first.value(), eq 0);
        assert_that!(second.value(), eq 1);
    });
}

#[test]
fn concurrent_acquisitions_return_distinct_indices() {
    loom::model(|| {
        let set = Arc::new(FixedSizeUniqueIndexSet::<2>::new());

        let other_set = Arc::clone(&set);
        let other = thread::spawn(move || {
            // SAFETY: The parent joins this thread and releases the returned index.
            unsafe { other_set.acquire_raw_index().unwrap() }
        });

        // SAFETY: Both raw indices will be released after checking their values.
        let first = unsafe { set.acquire_raw_index().unwrap() };
        let second = other.join().unwrap();
        assert_that!(first, lt 2);
        assert_that!(second, lt 2);
        assert_that!(first, ne second);
        assert_that!(
            set.acquire().unwrap_err(),
            eq UniqueIndexSetAcquireFailure::OutOfIndices
        );

        // SAFETY: These two indices were acquired as raw indices and are released once.
        assert_that!(unsafe { set.release_raw_index(first, ReleaseMode::Default) }, eq ReleaseState::Unlocked);
        assert_that!(unsafe { set.release_raw_index(second, ReleaseMode::Default) }, eq ReleaseState::Unlocked);
        assert_that!(set.borrowed_indices(), eq 0);
    });
}

#[test]
fn reacquiring_an_index_observes_the_previous_owners_write() {
    loom::model(|| {
        let set = Arc::new(FixedSizeUniqueIndexSet::<1>::new());
        let first = set.acquire().unwrap();
        let payload = Arc::new(AtomicUsize::new(0));

        let other_set = Arc::clone(&set);
        let other_payload = Arc::clone(&payload);
        let other = thread::spawn(move || {
            let index = loop {
                match other_set.acquire() {
                    Ok(index) => break index,
                    Err(UniqueIndexSetAcquireFailure::OutOfIndices) => thread::yield_now(),
                    Err(error) => panic!("unexpected acquire failure: {error:?}"),
                }
            };
            assert_that!(index.value(), eq 0);
            assert_that!(other_payload.load(Ordering::Relaxed), eq 42);
        });

        // Write after spawning so the handoff must publish the payload to the next owner.
        payload.store(42, Ordering::Relaxed);
        drop(first);
        other.join().unwrap();
        assert_that!(set.borrowed_indices(), eq 0);
    });
}
