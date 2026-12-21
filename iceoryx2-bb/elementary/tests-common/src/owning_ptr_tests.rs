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

use iceoryx2_bb_elementary::{bump_allocator::AllocationError, owning_pointer::OwningPointer};
use iceoryx2_bb_elementary_traits::pointer::Pointer;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;

#[derive(Debug)]
#[repr(align(128))]
struct OverAlignedType {
    _value: u64,
}

#[derive(Debug)]
struct MarkerError {
    code: u32,
}

impl core::fmt::Display for MarkerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "marker error with code {}", self.code)
    }
}

impl core::error::Error for MarkerError {}

#[test]
pub fn new_with_alloc_works() {
    const NUMBER_OF_ELEMENTS: usize = 24;

    let mut sut = OwningPointer::<u64>::new_with_alloc(NUMBER_OF_ELEMENTS).unwrap();

    for i in 0..NUMBER_OF_ELEMENTS {
        unsafe { sut.as_mut_ptr().add(i).write(i as u64 * 13) };
    }

    for i in 0..NUMBER_OF_ELEMENTS {
        assert_that!(unsafe { sut.as_ptr().add(i).read() }, eq i as u64 * 13);
    }
}

#[test]
pub fn new_with_alloc_zero_elements_still_allocates_one_element() {
    let mut sut = OwningPointer::<u64>::new_with_alloc(0).unwrap();

    unsafe { sut.as_mut_ptr().write(9128391) };

    assert_that!(unsafe { sut.as_ptr().read() }, eq 9128391);
}

#[test]
pub fn new_with_alloc_correct_size_and_alignment_of_type() {
    const NUMBER_OF_ELEMENTS: usize = 4;

    let sut = OwningPointer::<OverAlignedType>::new_with_alloc(NUMBER_OF_ELEMENTS).unwrap();

    assert_that!(sut.as_ptr(), aligned_to core::mem::align_of::<OverAlignedType>());
}

#[test]
pub fn new_with_alloc_works_with_core_error_types() {
    const NUMBER_OF_ELEMENTS: usize = 3;

    let mut sut = OwningPointer::<MarkerError>::new_with_alloc(NUMBER_OF_ELEMENTS).unwrap();

    for i in 0..NUMBER_OF_ELEMENTS {
        unsafe {
            sut.as_mut_ptr().add(i).write(MarkerError {
                code: i as u32 + 100,
            })
        };
    }

    for i in 0..NUMBER_OF_ELEMENTS {
        let element = unsafe { sut.as_ptr().add(i).read() };
        assert_that!(element.code, eq i as u32 + 100);
    }

    let element = unsafe { sut.as_ptr().read() };
    let error: &dyn core::error::Error = &element;
    assert_that!(error.source().is_none(), eq true);
}

#[test]
pub fn as_ptr_and_as_mut_ptr_point_to_the_same_address() {
    let mut sut = OwningPointer::<u64>::new_with_alloc(1).unwrap();

    assert_that!(sut.as_ptr() as usize, eq sut.as_mut_ptr() as usize);
    assert_that!(sut.is_initialized(), eq true);
}

#[test]
pub fn distinct_allocations_are_unequal() {
    let sut1 = OwningPointer::<u64>::new_with_alloc(1).unwrap();
    let sut2 = OwningPointer::<u64>::new_with_alloc(1).unwrap();

    assert_that!(sut1, ne sut2);
}

#[test]
pub fn drop_deallocates_the_owned_memory() {
    const ITERATIONS: usize = 128;

    for _ in 0..ITERATIONS {
        let mut sut = OwningPointer::<u64>::new_with_alloc(8).unwrap();
        unsafe { sut.as_mut_ptr().write(73) };
        assert_that!(unsafe { sut.as_ptr().read() }, eq 73);
    }
}

#[test]
pub fn new_with_alloc_returns_size_overflow_when_the_multiplication_overflows() {
    let sut = OwningPointer::<u64>::new_with_alloc(usize::MAX);

    assert_that!(sut, is_err);
    assert_that!(matches!(sut.err(), Some(AllocationError::SizeTooLarge)), eq true);
}

#[test]
pub fn new_with_alloc_size_overflow_hen_size_exceeds_isize_max() {
    let sut = OwningPointer::<u8>::new_with_alloc(usize::MAX);

    assert_that!(sut, is_err);
    assert_that!(matches!(sut.err(), Some(AllocationError::SizeTooLarge)), eq true);
}
