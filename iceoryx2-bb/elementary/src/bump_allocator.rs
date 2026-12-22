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

//! A **threadsafe** and **lock-free** bump allocator.
//! It can be allocated with `BumpAllocator::allocate()` but `BumpAllocator::deallocate`
//! deallocate all allocated chunks. See this: `https://os.phil-opp.com/allocator-designs/`
//! for more details.
//!
//! ```
//! use core::alloc::Layout;
//! use core::ptr::NonNull;
//!
//! use iceoryx2_bb_elementary::bump_allocator::BumpAllocator;
//! use iceoryx2_bb_elementary_traits::allocator::Allocate;
//! extern crate iceoryx2_bb_loggers;
//!
//! let mut memory = [0u8; 8192];
//! const MEM_SIZE: usize = 128;
//! const MEM_ALIGN: usize = 64;
//! let layout = Layout::from_size_align(MEM_SIZE, MEM_ALIGN).unwrap();
//!
//! let allocator = unsafe {BumpAllocator::new(
//!     NonNull::<u8>::from_ref(&memory[0]),
//!     memory.len(),
//! )};
//!
//! let mut memory = allocator.allocate(layout).unwrap();
//! ```

use core::{alloc::Layout, fmt::Display, ptr::NonNull};

use crate::math::align;
use crate::sync_pointer::SyncPointer;
use iceoryx2_bb_concurrency::atomic::AtomicUsize;
use iceoryx2_bb_concurrency::atomic::Ordering;
use iceoryx2_bb_elementary_traits::pointer::Pointer;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_log::fail;

pub use iceoryx2_bb_elementary_traits::allocator::{Allocate, AllocationError};

#[derive(Debug)]
#[repr(C)]
pub struct BumpAllocator {
    pub(crate) start: SyncPointer<u8>,
    next_free_offset: AtomicUsize,
    full_memory_size: usize,
}

unsafe impl ZeroCopySend for BumpAllocator {}

impl Display for BumpAllocator {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "BumpAllocator {{ start: {:?}, current_position: {}, size: {} }}",
            self.start,
            self.next_free_offset
                .load(core::sync::atomic::Ordering::Relaxed),
            self.full_memory_size,
        )
    }
}

impl BumpAllocator {
    /// Creates a new [`BumpAllocator`].
    ///
    /// # Safety
    ///
    ///  * The start memory location must point to valid memory for the lifetime of the BumpAllocator
    ///  * The full_memory_size must be dimensioned to cover only the range of the start memory location
    ///
    pub unsafe fn new(start: NonNull<u8>, full_memory_size: usize) -> Self {
        Self {
            start: SyncPointer::new(start.as_ptr()),
            next_free_offset: AtomicUsize::new(0),
            full_memory_size,
        }
    }

    pub fn start_address(&self) -> *const u8 {
        self.start.as_ptr()
    }

    pub fn used_space(&self) -> usize {
        self.next_free_offset.load(Ordering::Relaxed)
    }

    pub fn free_space(&self) -> usize {
        self.full_memory_size - self.used_space()
    }

    pub fn total_space(&self) -> usize {
        self.full_memory_size
    }

    /// Resets the allocator and frees all allocated memory. When previously allocated
    /// memory is used after this call it will cause undefined behavior.
    ///
    /// # Safety
    ///
    /// * ensure that all previously allocated memory is no longer in use after this call
    ///
    pub unsafe fn reset(&self) {
        self.next_free_offset.store(0, Ordering::Relaxed);
    }
}

fn allocation_end(offset: usize, size: usize, capacity: usize) -> Option<usize> {
    let end = offset.checked_add(size)?;
    (end <= capacity).then_some(end)
}

fn allocation_bounds(
    base: usize,
    capacity: usize,
    used: usize,
    layout: Layout,
) -> Option<(usize, usize)> {
    let address = base.checked_add(used)?;
    // Layout alignments are powers of two. Clearing the low bits gives the
    // largest aligned address that fits in usize.
    let last_aligned_address = !(layout.align() - 1);
    if address > last_aligned_address {
        return None;
    }

    let offset = align(address, layout.align()) - base;
    let end = allocation_end(offset, layout.size(), capacity)?;
    Some((offset, end))
}

impl Allocate<NonNull<u8>> for BumpAllocator {
    fn allocate(&self, layout: core::alloc::Layout) -> Result<NonNull<u8>, AllocationError> {
        let msg = "Unable to allocate chunk with";
        let mut aligned_offset;

        if layout.size() == 0 {
            fail!(from self, with AllocationError::SizeIsZero,
                "{} {:?} since the requested size was zero.", msg, layout);
        }
        let start = self.start.as_ptr() as usize;
        let mut current_next_free_offset = self
            .next_free_offset
            .load(core::sync::atomic::Ordering::Relaxed);

        loop {
            let Some((new_aligned_offset, new_next_free_offset)) = allocation_bounds(
                start,
                self.full_memory_size,
                current_next_free_offset,
                layout,
            ) else {
                fail!(from self, with AllocationError::OutOfMemory,
                    "{} {:?} since there is not enough memory available.", msg, layout);
            };
            aligned_offset = new_aligned_offset;
            match self.next_free_offset.compare_exchange_weak(
                current_next_free_offset,
                new_next_free_offset,
                core::sync::atomic::Ordering::Relaxed,
                core::sync::atomic::Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(v) => current_next_free_offset = v,
            }
        }

        Ok(unsafe { NonNull::new_unchecked(self.start.as_ptr().cast_mut().add(aligned_offset)) })
    }
}

#[cfg(test)]
mod tests {
    use super::allocation_bounds;
    use core::alloc::Layout;

    #[test]
    fn allocation_can_start_at_the_last_aligned_address() {
        const SIZE: usize = 1;
        const ALIGNMENT: usize = 4;
        // The largest multiple of ALIGNMENT that fits in usize.
        const LAST_ALIGNED_ADDRESS: usize = usize::MAX - (ALIGNMENT - 1);
        const CAPACITY: usize = SIZE;
        const USED: usize = 0;
        let layout = Layout::from_size_align(SIZE, ALIGNMENT).unwrap();

        assert_eq!(
            allocation_bounds(LAST_ALIGNED_ADDRESS, CAPACITY, USED, layout),
            Some((0, SIZE))
        );
    }
}

#[cfg(kani)]
mod verification {
    use super::*;

    fn alignment_padding(address: usize, alignment: usize) -> usize {
        address.wrapping_neg() & (alignment - 1)
    }

    #[kani::proof]
    #[kani::solver(z3)]
    fn padding_is_the_least_aligned_distance() {
        let address: usize = kani::any();
        let alignment: usize = kani::any();
        let distance: usize = kani::any();
        kani::assume(alignment.is_power_of_two());

        let padding = alignment_padding(address, alignment);
        assert!(padding < alignment);
        let mask = alignment - 1;
        assert!(address.wrapping_add(padding) & mask == 0);
        if address.wrapping_add(distance) & mask == 0 {
            assert!(padding <= distance);
        }
    }

    #[kani::proof]
    #[kani::solver(z3)]
    fn allocation_rejects_an_unrepresentable_aligned_address() {
        let base: usize = kani::any();
        let capacity: usize = kani::any();
        let used: usize = kani::any();
        let size: usize = kani::any();
        let alignment: usize = kani::any();
        kani::assume(base > 0 && capacity <= usize::MAX - base);
        kani::assume(capacity <= isize::MAX as usize);
        kani::assume(used <= capacity);
        kani::assume(alignment.is_power_of_two());
        // A nonempty Layout must fit in isize when rounded up to its alignment.
        kani::assume(size > 0 && size <= (isize::MAX as usize & !(alignment - 1)));

        // A block cannot fit if its aligned address exceeds the end of the address space.
        let address = base + used;
        let padding = alignment_padding(address, alignment);
        kani::assume(padding > usize::MAX - address);
        let layout = Layout::from_size_align(size, alignment).unwrap();
        assert!(allocation_bounds(base, capacity, used, layout).is_none());
    }

    #[kani::proof]
    #[kani::solver(z3)]
    fn allocation_reserves_the_first_aligned_block_if_it_fits() {
        let capacity: usize = kani::any();
        let used: usize = kani::any();
        let size: usize = kani::any();
        let alignment: usize = kani::any();
        let padding: usize = kani::any();
        kani::assume(used <= capacity && capacity <= isize::MAX as usize);
        kani::assume(alignment.is_power_of_two());
        kani::assume(size > 0 && size <= (isize::MAX as usize & !(alignment - 1)));
        // The aligned address from math::align is the first aligned address.
        kani::assume(padding < alignment);

        let offset = used + padding;
        let remaining = capacity - used;
        match allocation_end(offset, size, capacity) {
            Some(end) => {
                assert!(end - offset == size);
                assert!(used <= offset && offset < end && end <= capacity);
                kani::cover!(padding > 0);
                kani::cover!(end == capacity);
            }
            None => {
                assert!(padding > remaining || size > remaining - padding);
                kani::cover!(size <= remaining);
            }
        }
    }

    #[kani::proof]
    #[kani::solver(z3)]
    fn new_and_reset_restore_full_capacity() {
        let mut storage = [0u8; 1];
        let capacity: usize = kani::any();
        let used: usize = kani::any();
        kani::assume(used <= capacity && capacity <= isize::MAX as usize);

        let start = NonNull::from(&mut storage[0]);
        let allocator = unsafe { BumpAllocator::new(start, capacity) };
        assert!(allocator.used_space() == 0);
        assert!(allocator.total_space() == capacity);
        assert!(allocator.free_space() == capacity);

        allocator.next_free_offset.store(used, Ordering::Relaxed);
        assert!(allocator.used_space() == used);
        assert!(allocator.free_space() == capacity - used);
        assert!(allocator.start_address() == start.as_ptr());

        // SAFETY: The harness models the cursor directly and has no live allocations.
        unsafe { allocator.reset() };
        assert!(allocator.used_space() == 0);
        assert!(allocator.free_space() == capacity);
        assert!(allocator.total_space() == capacity);
        assert!(allocator.start_address() == start.as_ptr());
    }
}
