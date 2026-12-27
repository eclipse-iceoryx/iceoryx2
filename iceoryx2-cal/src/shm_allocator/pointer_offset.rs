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

use core::fmt::Debug;

use iceoryx2_bb_memory::pool_allocator::Allocation;

pub type SegmentIdUnderlyingType = u8;

/// Defines the [`SegmentId`] of a [`SharedMemory`](crate::shared_memory::SharedMemory)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentId(SegmentIdUnderlyingType);

impl SegmentId {
    /// Creates a new [`SegmentId`] from a given value.
    pub const fn new(value: SegmentIdUnderlyingType) -> Self {
        Self(value)
    }

    /// Returns the underlying value of the [`SegmentId`]
    pub const fn value(&self) -> SegmentIdUnderlyingType {
        self.0
    }

    /// Returns the maximum value the [`SegmentId`] supports.
    pub const fn max_segment_id() -> SegmentIdUnderlyingType {
        SegmentIdUnderlyingType::MAX
    }
}

/// An offset to a [`SharedMemory`](crate::shared_memory::SharedMemory) address. It requires the
///
/// [`SharedMemory::payload_start_address()`](crate::shared_memory::SharedMemory::payload_start_address())
/// of the corresponding [`SharedMemory`](crate::shared_memory::SharedMemory) to be converted into
/// an actual pointer.
///
/// Contains the offset and the corresponding [`SegmentId`].
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct PointerOffset(u64);

impl Allocation for PointerOffset {}

impl PointerOffset {
    /// Creates a new [`PointerOffset`] from the given offset value with the [`SegmentId`] == 0.
    ///
    /// The offset must be less than 2^56.
    pub const fn new(offset: usize) -> PointerOffset {
        const SEGMENT_ID: u8 = 0;
        Self::from_offset_and_segment_id(offset, SegmentId::new(SEGMENT_ID))
    }

    /// Creates a new [`PointerOffset`] from an offset and a [`SegmentId`].
    ///
    /// The offset must be less than 2^56.
    pub const fn from_offset_and_segment_id(offset: usize, segment_id: SegmentId) -> PointerOffset {
        Self(((offset as u64) << (SegmentIdUnderlyingType::BITS)) | segment_id.value() as u64)
    }

    /// Creates a new [`PointerOffset`] from a provided raw value.
    pub const fn from_value(value: u64) -> PointerOffset {
        Self(value)
    }

    /// Returns the underlying raw value of the [`PointerOffset`]
    pub const fn as_value(&self) -> u64 {
        self.0
    }

    /// Sets the [`SegmentId`] of the [`PointerOffset`].
    pub fn set_segment_id(&mut self, value: SegmentId) {
        self.0 &= !((1u64 << SegmentIdUnderlyingType::BITS) - 1);
        self.0 |= value.0 as u64;
    }

    /// Returns the offset.
    pub const fn offset(&self) -> usize {
        (self.0 >> (SegmentIdUnderlyingType::BITS)) as usize
    }

    /// Returns the [`SegmentId`].
    pub const fn segment_id(&self) -> SegmentId {
        SegmentId((self.0 & ((1u64 << SegmentIdUnderlyingType::BITS) - 1)) as u8)
    }
}

impl Debug for PointerOffset {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "PointerOffset {{ offset: {}, segment_id: {:?} }}",
            self.offset(),
            self.segment_id()
        )
    }
}

#[cfg(kani)]
mod verification {
    use super::*;

    // The segment id takes the lowest bits, the offset the remaining ones.
    const MAX_OFFSET: u64 = u64::MAX >> SegmentIdUnderlyingType::BITS;

    #[kani::proof]
    #[kani::solver(z3)]
    fn offset_and_segment_id_are_returned_unchanged() {
        let offset: usize = kani::any();
        kani::assume(offset as u64 <= MAX_OFFSET);
        let segment_id = SegmentId::new(kani::any());

        let pointer_offset = PointerOffset::from_offset_and_segment_id(offset, segment_id);
        assert!(pointer_offset.offset() == offset);
        assert!(pointer_offset.segment_id() == segment_id);

        let pointer_offset = PointerOffset::new(offset);
        assert!(pointer_offset.offset() == offset);
        assert!(pointer_offset.segment_id() == SegmentId::new(0));
        kani::cover!(offset as u64 == MAX_OFFSET);
    }

    #[kani::proof]
    #[kani::solver(z3)]
    fn set_segment_id_keeps_the_offset() {
        // Receivers create it from a raw value, so every u64 is possible.
        let mut pointer_offset = PointerOffset::from_value(kani::any());
        let offset = pointer_offset.offset();
        let segment_id = SegmentId::new(kani::any());

        pointer_offset.set_segment_id(segment_id);
        assert!(pointer_offset.offset() == offset);
        assert!(pointer_offset.segment_id() == segment_id);
    }
}
