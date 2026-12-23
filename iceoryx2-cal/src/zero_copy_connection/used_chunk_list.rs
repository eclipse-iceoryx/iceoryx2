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

use core::alloc::Layout;

use iceoryx2_bb_concurrency::atomic::AtomicBool;
use iceoryx2_bb_concurrency::atomic::AtomicU64;
use iceoryx2_bb_concurrency::atomic::AtomicUsize;
use iceoryx2_bb_concurrency::atomic::Ordering;
use iceoryx2_bb_elementary::owning_pointer::OwningPointer;
use iceoryx2_bb_elementary::{
    bump_allocator::BumpAllocator,
    relocatable_pointer::{Pointer, RelocatablePointer},
};
use iceoryx2_bb_elementary_traits::relocatable_container::RelocatableContainer;
use iceoryx2_log::{fail, fatal_panic};

pub type UsedChunkList = details::UsedChunkList<OwningPointer<AtomicU64>>;
pub type RelocatableUsedChunkList = details::UsedChunkList<RelocatablePointer<AtomicU64>>;

pub mod details {
    use core::fmt::Debug;
    use core::ptr::NonNull;
    use iceoryx2_bb_elementary::math::unaligned_mem_size;
    use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;

    use super::*;

    const BITS_PER_WORD: usize = u64::BITS as usize;

    /// Supports only a single writer since `update_len()` and the bit updates
    /// are not atomic read-modify-write operations. It implements [`Sync`] only so that it can
    /// be placed in shared memory, the zero copy `Sender` is `!Sync` and enforces the single writer.
    #[derive(Debug)]
    #[repr(C)]
    pub struct UsedChunkList<PointerType: Pointer<AtomicU64>> {
        data_ptr: PointerType,
        capacity: usize,
        is_memory_initialized: AtomicBool,
        len: AtomicUsize,
    }

    unsafe impl<PointerType: Pointer<AtomicU64> + ZeroCopySend> ZeroCopySend
        for UsedChunkList<PointerType>
    {
    }
    unsafe impl<PointerType: Pointer<AtomicU64>> Send for UsedChunkList<PointerType> {}
    unsafe impl<PointerType: Pointer<AtomicU64>> Sync for UsedChunkList<PointerType> {}

    impl UsedChunkList<OwningPointer<AtomicU64>> {
        pub fn new(capacity: usize) -> Self {
            let number_of_words = capacity.div_ceil(BITS_PER_WORD);
            let Ok(mut data_ptr) = OwningPointer::<AtomicU64>::new_with_alloc(number_of_words)
            else {
                fatal_panic!("Error while obtaining the OwningPointer in UsedChunkList.");
            };

            for i in 0..number_of_words {
                unsafe { data_ptr.as_mut_ptr().add(i).write(AtomicU64::new(0)) };
            }

            Self {
                data_ptr,
                capacity,
                is_memory_initialized: AtomicBool::new(true),
                len: AtomicUsize::new(0),
            }
        }
    }

    impl RelocatableContainer for UsedChunkList<RelocatablePointer<AtomicU64>> {
        unsafe fn new_uninit(capacity: usize) -> Self {
            Self {
                data_ptr: unsafe { RelocatablePointer::new_uninit() },
                capacity,
                is_memory_initialized: AtomicBool::new(false),
                len: AtomicUsize::new(0),
            }
        }

        unsafe fn init<T: iceoryx2_bb_elementary_traits::allocator::Allocate<NonNull<u8>>>(
            &mut self,
            allocator: &T,
        ) -> Result<(), iceoryx2_bb_elementary_traits::allocator::AllocationError> {
            if self.is_memory_initialized.load(Ordering::Relaxed) {
                fatal_panic!(from self,
                "Memory already initialized. Initializing it twice may lead to undefined behavior.");
            }

            let number_of_words = self.capacity.div_ceil(BITS_PER_WORD);
            let memory = fail!(from self, when allocator
                .allocate(unsafe {
                    Layout::from_size_align_unchecked(
                        core::mem::size_of::<AtomicU64>() * number_of_words,
                        core::mem::align_of::<AtomicU64>())
                }),
                "Failed to initialize since the allocation of the data memory failed.");

            unsafe { self.data_ptr.init(memory) };
            for i in 0..number_of_words {
                unsafe {
                    (self.data_ptr.as_ptr() as *mut AtomicU64)
                        .add(i)
                        .write(AtomicU64::new(0))
                }
            }

            // relaxed is sufficient since no relocatable container can be used
            // before init was called. Meaning, it is not allowed to send or share
            // the container with other threads when it is in an uninitialized state.
            self.is_memory_initialized.store(true, Ordering::Relaxed);

            Ok(())
        }

        fn memory_size(capacity: usize) -> usize {
            Self::const_memory_size(capacity)
        }
    }

    impl<PointerType: Pointer<AtomicU64> + Debug> UsedChunkList<PointerType> {
        pub const fn const_memory_size(capacity: usize) -> usize {
            unaligned_mem_size::<AtomicU64>(capacity.div_ceil(BITS_PER_WORD))
        }

        pub fn capacity(&self) -> usize {
            self.capacity
        }

        #[inline(always)]
        fn verify_init(&self, source: &str) {
            debug_assert!(
                self.is_memory_initialized.load(Ordering::Relaxed),
                "Undefined behavior when calling \"{source}\" and the object is not initialized."
            );
        }

        fn set(&self, idx: usize, value: bool) -> bool {
            self.verify_init("set");
            if idx >= self.capacity {
                fatal_panic!(from "UsedChunkList::set()", "This should never happen. Out of bounds access with index {idx}");
            }

            // a single writer requires no read-modify-write, and skipping the store when nothing
            // changes avoids taking the cache line exclusively
            let word = unsafe { &*self.data_ptr.as_ptr().add(idx / BITS_PER_WORD) };
            let mask = 1 << (idx % BITS_PER_WORD);
            let previous = word.load(Ordering::Relaxed);
            let updated = if value {
                previous | mask
            } else {
                previous & !mask
            };
            if updated != previous {
                word.store(updated, Ordering::Relaxed);
            }

            previous & mask != 0
        }

        // load and store instead of a read-modify-write is fine since the list is only
        // modified from a single thread
        fn update_len(&self, len_change: isize) {
            let len = self.len.load(Ordering::Relaxed) as isize;
            self.len
                .store((len + len_change) as usize, Ordering::Relaxed);
        }

        pub fn insert(&self, value: usize) -> bool {
            let was_unused = !self.set(value, true);
            if was_unused {
                self.update_len(1);
            }
            was_unused
        }

        pub fn remove(&self, value: usize) -> bool {
            let was_used = self.set(value, false);
            if was_used {
                self.update_len(-1);
            }
            was_used
        }

        pub fn is_empty(&self) -> bool {
            self.verify_init("is_empty");
            self.len.load(Ordering::Relaxed) == 0
        }

        pub fn remove_all<F: FnMut(usize)>(&self, mut callback: F) {
            self.verify_init("remove_all");

            for i in 0..self.capacity.div_ceil(BITS_PER_WORD) {
                if self.is_empty() {
                    return;
                }

                let word = unsafe { &*self.data_ptr.as_ptr().add(i) };
                let bits = word.load(Ordering::Relaxed);
                if bits == 0 {
                    continue;
                }

                word.store(0, Ordering::Relaxed);
                self.update_len(-(bits.count_ones() as isize));
                for bit in 0..BITS_PER_WORD {
                    if bits & (1 << bit) != 0 {
                        callback(i * BITS_PER_WORD + bit);
                    }
                }
            }
        }
    }
}

#[derive(Debug)]
#[repr(C)]
pub struct FixedSizeUsedChunkList<const CAPACITY: usize> {
    list: RelocatableUsedChunkList,
    data: [AtomicU64; CAPACITY],
}

impl<const CAPACITY: usize> Default for FixedSizeUsedChunkList<CAPACITY> {
    fn default() -> Self {
        let mut new_self = Self {
            list: unsafe { RelocatableUsedChunkList::new_uninit(CAPACITY) },
            data: [const { AtomicU64::new(0) }; CAPACITY],
        };

        // SAFETY: Creating a pointer to an existing member is always not null
        unsafe {
            let data_ptr =
                core::ptr::NonNull::<u8>::new_unchecked(new_self.data.as_mut_ptr().cast());

            let allocator =
                BumpAllocator::new(data_ptr, core::mem::size_of_val(new_self.data.as_ref()));

            new_self
                .list
                .init(&allocator)
                .expect("All required memory is preallocated.")
        };
        new_self
    }
}

impl<const CAPACITY: usize> FixedSizeUsedChunkList<CAPACITY> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, value: usize) -> bool {
        self.list.insert(value)
    }

    pub fn remove_all<F: FnMut(usize)>(&mut self, callback: F) {
        self.list.remove_all(callback)
    }

    pub const fn capacity(&self) -> usize {
        CAPACITY
    }

    pub fn remove(&self, value: usize) -> bool {
        self.list.remove(value)
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
