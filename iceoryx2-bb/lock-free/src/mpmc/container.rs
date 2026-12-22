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

//! A simplistic **threadsafe** and **lock-free** container which contains element in an
//! unspecified order.
//!
//! Elements can be added with [`Container::add()`]. The method returns an [`ContainerHandle`] that
//! can be used to remove the element with [`Container::remove()`]. Elements are stored under a fixed index
//! which is guaranteed to never change. The index can be acquired inside the callback of
//! [`ContainerState::for_each()`].
//!
//! To iterate/acquire all container elements
//! a [`ContainerState`] has to be created with [`Container::get_state()`] and can be updated with
//! [`Container::update_state()`].
//!
//! # Example
//!
//! ```
//! # extern crate iceoryx2_bb_loggers;
//!
//! use iceoryx2_bb_lock_free::mpmc::container::*;
//!
//! const CAPACITY: usize = 139;
//! let container = FixedSizeContainer::<u32, CAPACITY>::new();
//! let mut stored_indices = vec![];
//! let owner_id = OwnerId::new(8192).unwrap();
//!
//! match unsafe { container.add(1234567, owner_id) } {
//!     Ok(index) => stored_indices.push(index),
//!     Err(_) => println!("container is full"),
//! };
//!
//! let mut state = container.get_state();
//! state.for_each(|index: usize, value: &u32| {
//!     println!("index: {}, value: {}", index, value);
//!     CallbackProgression::Continue
//! });
//!
//! stored_indices.clear();
//!
//! if unsafe { container.update_state(&mut state) } {
//!     println!("container state has changed");
//!     state.for_each(|index: usize, value: &u32| {
//!         println!("index: {}, value: {}", index, value);
//!         CallbackProgression::Continue
//!     });
//! }
//! ```

extern crate alloc;
use core::ptr::NonNull;

pub use crate::mpmc::robust_unique_index_set::OwnerId;
pub use iceoryx2_bb_elementary::CallbackProgression;

use crate::mpmc::robust_unique_index_set::{RobustUniqueIndexSet, StaticRobustUniqueIndexSetData};
use crate::mpmc::unique_index_set_enums::{
    ReleaseMode, ReleaseState, UniqueIndexSetAcquireFailure,
};
use alloc::vec;
use alloc::vec::Vec;
use core::alloc::Layout;
use core::fmt::Debug;
use core::mem::MaybeUninit;
use iceoryx2_bb_concurrency::atomic::Ordering;
use iceoryx2_bb_concurrency::atomic::{AtomicBool, AtomicU64};
use iceoryx2_bb_concurrency::cell::{Cell, UnsafeCell};
use iceoryx2_bb_elementary::bump_allocator::BumpAllocator;
use iceoryx2_bb_elementary::math::align_to;
use iceoryx2_bb_elementary::math::unaligned_mem_size;
use iceoryx2_bb_elementary::relocatable_pointer::RelocatablePointer;
use iceoryx2_bb_elementary::unique_id::UniqueId;
use iceoryx2_bb_elementary_traits::allocator::Allocate;
use iceoryx2_bb_elementary_traits::allocator::AllocationError;
use iceoryx2_bb_elementary_traits::pointer::Pointer;
use iceoryx2_bb_elementary_traits::relocatable_container::RelocatableContainer;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_log::{fail, fatal_panic};

/// States the reason why an element could not be added to the [`Container`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerAddFailure {
    /// The new element would exceed the maximum [`Container::capacity()`].
    OutOfSpace,
    /// The last element was removed from the [`Container`] with the option
    /// [`ReleaseMode::LockIfLastIndex`] which prevents adding new elements when the [`Container`]
    /// reached the [`Container::is_empty()`] state.
    IsLocked,
}

impl From<UniqueIndexSetAcquireFailure> for ContainerAddFailure {
    fn from(value: UniqueIndexSetAcquireFailure) -> Self {
        match value {
            UniqueIndexSetAcquireFailure::IsLocked => ContainerAddFailure::IsLocked,
            UniqueIndexSetAcquireFailure::OutOfIndices => ContainerAddFailure::OutOfSpace,
        }
    }
}

/// States the reason why a [`ContainerHandle`] could not be removed to the [`Container`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerRemoveError {
    /// The [`ContainerHandle`] is not part of the container. Either it is a double remove, belongs to
    /// a different [`Container`] or it was forcefully removed with [`Container::recover()`].
    ContainerHandleNotOwnedByContainer,
}

/// A handle that corresponds to an element inside the [`Container`]. Will be acquired when using
/// [`Container::add()`] and can be released with [`Container::remove()`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContainerHandle {
    index: usize,
    owner_id: OwnerId,
    container_id: u64,
}

impl ContainerHandle {
    /// Returns the underlying index of the container handle
    pub fn index(&self) -> usize {
        self.index
    }
}

/// Contains a state of the [`Container`]. Can be created with [`Container::get_state()`] and
/// updated when the [`Container`] has changed with [`Container::update_state()`].
#[derive(Debug)]
pub struct ContainerState<T: Copy + Debug> {
    container_id: u64,
    current_change_counter: u64,
    data: Vec<MaybeUninit<T>>,
    element_generation_counter: Vec<u64>,
}

impl<T: Copy + Debug> ContainerState<T> {
    fn new(container_id: u64, capacity: usize) -> Self {
        Self {
            container_id,
            current_change_counter: 0,
            data: vec![MaybeUninit::uninit(); capacity],
            element_generation_counter: vec![0; capacity],
        }
    }

    /// Iterates over all elements and calls the callback for each of them, providing the
    /// index of the element and a reference to the underlying value.
    /// **Note:** The index of a value never changes as long as it is stored inside the container.
    ///
    /// ```
    /// # extern crate iceoryx2_bb_loggers;
    ///
    /// use iceoryx2_bb_lock_free::mpmc::container::*;
    ///
    /// let container = FixedSizeContainer::<u128, 128>::new();
    ///
    /// let mut state = container.get_state();
    /// state.for_each(|index: usize, value: &u128| {
    ///     println!("index: {}, value: {}", index, value);
    ///     CallbackProgression::Continue
    /// });
    /// ```
    pub fn for_each<F: FnMut(usize, &T) -> CallbackProgression>(&self, mut callback: F) {
        for index in 0..self.data.len() {
            if Container::<T>::contains_data(self.element_generation_counter[index])
                && callback(index, unsafe { self.data[index].assume_init_ref() })
                    == CallbackProgression::Stop
            {
                return;
            }
        }
    }

    /// Returns the element at the given index, if occupied
    pub fn get(&self, index: usize) -> Option<&T> {
        if Container::<T>::contains_data(self.element_generation_counter[index]) {
            Some(unsafe { self.data[index].assume_init_ref() })
        } else {
            None
        }
    }
}

/// A **threadsafe** and **lock-free** runtime fixed size container. The compile time fixed size
/// container is called [`FixedSizeContainer`].
///
/// **Restriction:** T is not allowed to implement [`Drop`], it must be trivially droppable!
#[repr(C)]
#[derive(Debug)]
pub struct Container<T: Copy + Debug> {
    // must be first member, otherwise the offset calculations fail
    element_generation_counter_ptr: RelocatablePointer<AtomicU64>,
    data_ptr: RelocatablePointer<UnsafeCell<MaybeUninit<T>>>,
    capacity: usize,
    change_counter: AtomicU64,
    is_initialized: AtomicBool,
    container_id: UniqueId,
    // must be the last member, since it is a relocatable container as well and then the offset
    // calculations would again fail
    index_set: RobustUniqueIndexSet,
}

unsafe impl<T: Copy + Debug + ZeroCopySend> ZeroCopySend for Container<T> {}
unsafe impl<T: Copy + Debug> Send for Container<T> {}
unsafe impl<T: Copy + Debug> Sync for Container<T> {}

impl<T: Copy + Debug> RelocatableContainer for Container<T> {
    unsafe fn new_uninit(capacity: usize) -> Self {
        let distance_to_active_index =
            (core::mem::size_of::<Self>() + RobustUniqueIndexSet::memory_size(capacity)) as isize;
        Self {
            container_id: UniqueId::new(),
            element_generation_counter_ptr: RelocatablePointer::new(distance_to_active_index),
            data_ptr: RelocatablePointer::new(align_to::<MaybeUninit<T>>(
                distance_to_active_index as usize + capacity * core::mem::size_of::<AtomicBool>(),
            ) as isize),
            capacity,
            change_counter: AtomicU64::new(0),
            index_set: unsafe { RobustUniqueIndexSet::new_uninit(capacity) },
            is_initialized: AtomicBool::new(false),
        }
    }

    unsafe fn init<Allocator: Allocate<NonNull<u8>>>(
        &mut self,
        allocator: &Allocator,
    ) -> Result<(), AllocationError> {
        if self.is_initialized.load(Ordering::Relaxed) {
            fatal_panic!(from self, "Memory already initialized. Initializing it twice may lead to undefined behavior.");
        }
        let msg = "Unable to initialize";
        unsafe {
            fail!(from self, when self.index_set.init(allocator),
            "{} since the underlying UniqueIndexSet could not be initialized", msg);

            self.element_generation_counter_ptr.init(fail!(from self, when allocator.allocate(Layout::from_size_align_unchecked(
                        core::mem::size_of::<AtomicU64>() * self.capacity,
                        core::mem::align_of::<AtomicU64>())), "{} since the allocation of the active index memory failed.",
                msg));
            self.data_ptr.init(
                fail!(from self, when allocator.allocate(Layout::from_size_align_unchecked(
                        core::mem::size_of::<T>() * self.capacity,
                        core::mem::align_of::<T>())),
                    "{} since the allocation of the data memory failed.", msg
                ),
            );

            for i in 0..self.capacity {
                (self.element_generation_counter_ptr.as_ptr() as *mut AtomicU64)
                    .add(i)
                    .write(AtomicU64::new(0));
                (self.data_ptr.as_ptr() as *mut UnsafeCell<MaybeUninit<T>>)
                    .add(i)
                    .write(UnsafeCell::new(MaybeUninit::uninit()));
            }
        }
        self.is_initialized.store(true, Ordering::Relaxed);

        Ok(())
    }

    fn memory_size(capacity: usize) -> usize {
        Self::const_memory_size(capacity)
    }
}

impl<T: Copy + Debug> Container<T> {
    #[inline(always)]
    fn verify_init(&self, source: &str) {
        debug_assert!(
            self.is_initialized.load(Ordering::Relaxed),
            "Undefined behavior when calling Container<{}>::{} and the object is not initialized with 'init'.",
            core::any::type_name::<T>(),
            source
        );
    }

    /// Returns the required memory size of the data segment of the [`Container`].
    pub const fn const_memory_size(capacity: usize) -> usize {
        RobustUniqueIndexSet::const_memory_size(capacity)
        //  ActiveIndexPtr
        + unaligned_mem_size::<AtomicU64>(capacity)
        // data ptr
        + unaligned_mem_size::<T>(capacity)
    }

    /// Returns the capacity of the container.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns true if the container is locked, otherwise false.
    /// If the [`Container`] is locked no more elements can be added to it.
    pub fn is_locked(&self) -> bool {
        self.index_set.is_locked()
    }

    /// Returns the current len of the container
    pub fn len(&self) -> usize {
        self.index_set.borrowed_indices()
    }

    /// Returns true if the container is empty, otherwise false
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Adds a new element to the [`Container`]. If there is no more space available it returns
    /// [`None`], otherwise [`Some`] containing the the index value to the underlying element.
    ///
    /// Must be released with [`FixedSizeContainer::remove()`].
    ///
    /// # Safety
    ///
    ///  * Ensure that [`Container::init()`] was called before calling this method
    ///
    pub unsafe fn add(
        &self,
        value: T,
        owner_id: OwnerId,
    ) -> Result<(*const T, ContainerHandle), ContainerAddFailure> {
        self.verify_init("add()");

        unsafe {
            let index = self.index_set.acquire(owner_id)?;

            let element_generation_counter =
                &*self.element_generation_counter_ptr.as_ptr().add(index as _);

            let current_element_generation_counter =
                element_generation_counter.load(Ordering::Acquire);

            // Race against: `Self::remove()` and `Self::recover()` the index could
            // have been returned to the `index_set` but the element generation count
            // does not yet markt the element as empty.
            //
            // This could cause a data race in `Self::update_state()` when it is not
            // marked as empty before the data is written. Otherwise the `update_state`
            // might read it while it is written. When `update_state` returns before
            // we reach the `fetch_add` of `element_generation_count` we return
            // corrupted data.
            if Self::contains_data(current_element_generation_counter) {
                // MUST HAPPEN BEFORE copy_nonoverlapping
                // if it fails, we lost the race and `Self::remove` or `Self::recover()`
                // have set the element to empty.
                let _dont_care = element_generation_counter.compare_exchange(
                    current_element_generation_counter,
                    current_element_generation_counter + 1,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
            }

            core::ptr::copy_nonoverlapping(
                &value,
                (*self.data_ptr.as_ptr().add(index as _)).get().cast(),
                1,
            );

            //////////////////////////////////////
            // SYNC POINT all atomic operations with reading data values
            //////////////////////////////////////
            element_generation_counter.fetch_add(1, Ordering::Release);

            // MUST HAPPEN AFTER all other operations
            self.change_counter.fetch_add(1, Ordering::Release);

            Ok((
                (*self.data_ptr.as_ptr().add(index as _)).get().cast(),
                ContainerHandle {
                    index,
                    owner_id,
                    container_id: self.container_id.value(),
                },
            ))
        }
    }

    /// Searches for all elements corresponding to the given owner ID.
    ///
    /// The obtained information can be out of date right after the return of the
    /// function when the item was concurrently removed.
    ///
    /// # Safety
    ///
    ///  * Ensure that [`Container::init()`] was called before calling this method
    ///  * The data can become invalid any time. The user has to ensure that there
    ///    is no invalidation during the lifetime of the data pointer passed to the
    ///    `callback`
    ///
    pub unsafe fn find<F: FnMut(*const T, ContainerHandle) -> CallbackProgression>(
        &self,
        owner_id: OwnerId,
        mut callback: F,
    ) -> usize {
        self.verify_init("find()");

        unsafe {
            self.index_set.find(owner_id, |index| {
                let element_generation_counter =
                    &*self.element_generation_counter_ptr.as_ptr().add(index as _);

                //////////////////////////////////////
                // SYNC POINT synchronize the data from the index
                //////////////////////////////////////
                let gen_count = element_generation_counter.load(Ordering::Acquire);

                // only pass the data to the callback if the slot is valid and the generation counter did not change
                if Self::contains_data(gen_count) {
                    let data = (*self.data_ptr.as_ptr().add(index as _)).get().cast();

                    //////////////////////////////////////
                    // SYNC POINT prevent reordering of the data after the check if the data was changed during reading the pointer
                    //////////////////////////////////////
                    if element_generation_counter
                        .compare_exchange(
                            gen_count,
                            gen_count,
                            Ordering::Release,
                            Ordering::Acquire,
                        )
                        .is_ok()
                    {
                        callback(
                            data,
                            ContainerHandle {
                                index,
                                owner_id,
                                container_id: self.container_id.value(),
                            },
                        )
                    } else {
                        CallbackProgression::Continue
                    }
                } else {
                    CallbackProgression::Continue
                }
            })
        }
    }

    /// Useful in IPC context when an application holding the UniqueIndex has died.
    ///
    /// # Safety
    ///
    ///  * Ensure that [`Container::init()`] was called before calling this method
    ///  * Ensure that no one else possesses the [`ContainerHandle`] and the index was unrecoverable
    ///    lost
    ///  * Ensure that the `handle` was acquired by the same [`Container`]
    ///    with [`Container::add()`], otherwise the method will panic.
    ///
    /// **Important:** If the [`ContainerHandle`] still exists it causes double frees or freeing an index
    /// which was allocated afterwards
    ///
    pub unsafe fn remove(
        &self,
        handle: ContainerHandle,
        mode: ReleaseMode,
    ) -> Result<ReleaseState, ContainerRemoveError> {
        self.verify_init("remove()");
        debug_assert!(
            handle.container_id == self.container_id.value(),
            "The ContainerHandle used as handle was not created by this Container instance."
        );

        let element_generation_counter = unsafe {
            &*self
                .element_generation_counter_ptr
                .as_ptr()
                .add(handle.index)
        };
        let current_element_generation_counter = element_generation_counter.load(Ordering::Acquire);

        let release_state = match unsafe {
            self.index_set.release(handle.index, handle.owner_id, mode)
        } {
            Ok(state) => {
                // Race against: `Self::add()`
                // * index is already released and could be acquired by `Self::add()`
                // * `Self::add()` increments counter to % 2 == 1 when finished populating data
                // * when this comes after without case, the element is set to empty
                let _dont_care = element_generation_counter.compare_exchange(
                    current_element_generation_counter,
                    current_element_generation_counter + 1,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
                state
            }
            Err(_) => {
                fail!(from self,
                        with ContainerRemoveError::ContainerHandleNotOwnedByContainer,
                        "Since the provided container handle {handle:?} is not owned by this container.");
            }
        };

        // MUST HAPPEN AFTER all other operations
        self.change_counter.fetch_add(1, Ordering::Release);
        Ok(release_state)
    }

    /// Returns [`ContainerState`] which contains all elements of this container. Be aware that
    /// this state can be out of date as soon as it is returned from this function.
    ///
    /// # Safety
    ///
    ///  * Ensure that [`Container::init()`] was called before calling this method
    ///
    pub unsafe fn get_state(&self) -> ContainerState<T> {
        self.verify_init("get_state()");

        let mut state = ContainerState::new(self.container_id.value(), self.capacity);
        unsafe {
            self.update_state(&mut state);
        }
        state
    }

    /// Recovers and releases all entries the dead [`OwnerId`] owned. It assumes that the dead owner
    /// maybe died while adding some entry, therefore it removes all entries where the
    /// [`OwnerId`] does not contain any data or where there was data and the provided predicate
    /// returned [`true`].
    ///
    /// # Safety
    ///
    ///  * Ensure that [`Container::init()`] was called before calling this method
    ///  * All existing [`ContainerHandle`] that belong to the [`OwnerId`] must never be removed with
    ///    [`Container::remove()`] otherwise we corrupt the state.
    ///
    pub unsafe fn recover<F: FnMut(T) -> bool>(
        &self,
        dead_owner_id: OwnerId,
        mut predicate: F,
        mode: ReleaseMode,
    ) -> ReleaseState {
        self.verify_init("recover()");

        // this is a RefCell since the current generation count needs to be borrowed twice as mutable,
        // once it the predicate to store the generation count before the entry is released and
        // afterwards to set the entry to empty if no other thread has in the meantime acquired the new
        // index and repaired it
        let current_element_generation_count = Cell::new(0u64);

        let p = |owner_id, index| {
            let element_generation_counter =
                unsafe { &*self.element_generation_counter_ptr.as_ptr().add(index) };

            if dead_owner_id != owner_id {
                return false;
            }

            //////////////////////////////////////
            // SYNC POINT with reading data values
            //////////////////////////////////////
            let mut current_gen_count = element_generation_counter.load(Ordering::Acquire);
            current_element_generation_count.set(current_gen_count);

            loop {
                if Self::contains_data(current_gen_count) {
                    let mut contents = MaybeUninit::<T>::uninit();
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            (*self.data_ptr.as_ptr().add(index)).get(),
                            contents.as_mut_ptr().cast(),
                            1,
                        )
                    };

                    let old_gen_count = current_gen_count;
                    if let Err(v) = element_generation_counter.compare_exchange(
                        old_gen_count,
                        old_gen_count,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        current_gen_count = v;
                    }

                    current_element_generation_count.set(current_gen_count);

                    if current_gen_count != old_gen_count {
                        continue;
                    }

                    return predicate(unsafe { contents.assume_init_read() });
                } else {
                    return true;
                }
            }
        };

        let on_success = |_owner_id, index| {
            let v = current_element_generation_count.get();

            // Race against: `Self::add()`
            // * index is already released and could be acquired by `Self::add()`
            // * `Self::add()` increments counter to % 2 == 1 when finished populating data
            // * when this comes after without case, the element is set to empty
            let _dont_care = unsafe { &*self.element_generation_counter_ptr.as_ptr().add(index) }
                .compare_exchange(v, v + 1, Ordering::Relaxed, Ordering::Relaxed);
        };

        let result = unsafe { self.index_set.recover(mode, p, on_success) };

        // MUST HAPPEN AFTER all other operations
        self.change_counter.fetch_add(1, Ordering::Release);

        result
    }

    /// Syncs the [`ContainerState`] with the current state of the [`Container`]. If the state has
    /// changed it returns true, otherwise false.
    ///
    /// # Safety
    ///
    ///  * Ensure that [`Container::init()`] was called before calling this method
    ///  * Ensure that the input argument `previous_state` was acquired by the same [`Container`]
    ///    with [`Container::get_state()`], otherwise the method will panic.
    ///
    pub unsafe fn update_state(&self, previous_state: &mut ContainerState<T>) -> bool {
        debug_assert!(
            previous_state.container_id == self.container_id.value(),
            "The ContainerState used as previous_state was not created by this Container instance."
        );

        // MUST HAPPEN BEFORE all other operations
        let current_change_counter = self.change_counter.load(Ordering::Acquire);

        if previous_state.current_change_counter == current_change_counter {
            return false;
        }

        // must be set once here, if the current_change_counter changes in the loop below
        // the previous_state is updated again with the next clone_state iteration
        previous_state.current_change_counter = current_change_counter;
        let element_generation_counter_ptr = self.element_generation_counter_ptr.as_ptr();

        for i in 0..self.capacity {
            let element_generation_counter = unsafe { &*element_generation_counter_ptr.add(i) };

            // go through here element by element and do not start the operation from the
            // beginning when the content has changed.
            // only copy single entries otherwise we encounter starvation since this is a
            // heavy-weight operation

            //////////////////////////////////////
            // SYNC POINT with reading data values
            //////////////////////////////////////
            let mut current_element_generation_count =
                element_generation_counter.load(Ordering::Acquire);

            loop {
                if current_element_generation_count == previous_state.element_generation_counter[i]
                {
                    break;
                }

                previous_state.element_generation_counter[i] = current_element_generation_count;
                unsafe {
                    if Self::contains_data(previous_state.element_generation_counter[i]) {
                        core::ptr::copy_nonoverlapping(
                            (*self.data_ptr.as_ptr().add(i)).get(),
                            previous_state.data.as_mut_ptr().add(i),
                            1,
                        );
                    }

                    //////////////////////////////////////
                    // SYNC POINT with reading data values, required when something has changed while reading the memory
                    //////////////////////////////////////
                    match element_generation_counter.compare_exchange(
                        current_element_generation_count,
                        current_element_generation_count,
                        Ordering::AcqRel,
                        Ordering::SeqCst,
                    ) {
                        Ok(_) => break,
                        Err(v) => current_element_generation_count = v,
                    }
                }
            }
        }

        true
    }

    fn contains_data(generation_counter: u64) -> bool {
        generation_counter % 2 == 1
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct FixedSizeContainerData<T: Copy + Debug, const CAPACITY: usize> {
    // DO NOT CHANGE MEMBER ORDER UniqueIndexSet variable data
    unique_index_set_data: StaticRobustUniqueIndexSetData<CAPACITY>,

    // DO NOT CHANGE MEMBER ORDER actual Container variable data
    active_index: [AtomicU64; CAPACITY],
    data: [UnsafeCell<MaybeUninit<T>>; CAPACITY],
}

unsafe impl<T: Copy + Debug + ZeroCopySend, const CAPACITY: usize> ZeroCopySend
    for FixedSizeContainerData<T, CAPACITY>
{
}

impl<T: Copy + Debug, const CAPACITY: usize> Default for FixedSizeContainerData<T, CAPACITY> {
    fn default() -> Self {
        Self {
            unique_index_set_data: StaticRobustUniqueIndexSetData::default(),
            #[cfg(not(loom))]
            active_index: [const { AtomicU64::new(0) }; CAPACITY],
            #[cfg(loom)]
            active_index: core::array::from_fn(|_| AtomicU64::new(0)),
            #[cfg(not(loom))]
            data: [const { UnsafeCell::new(MaybeUninit::uninit()) }; CAPACITY],
            #[cfg(loom)]
            data: core::array::from_fn(|_| UnsafeCell::new(MaybeUninit::uninit())),
        }
    }
}

impl<T: Copy + Debug, const CAPACITY: usize> FixedSizeContainerData<T, CAPACITY> {
    fn allocator(&mut self) -> BumpAllocator {
        // SAFETY: Creating a pointer to an existing member is always not null
        unsafe {
            let data_ptr =
                NonNull::<u8>::new_unchecked(self.unique_index_set_data.cells.as_mut_ptr().cast());

            BumpAllocator::new(data_ptr, core::mem::size_of::<Self>())
        }
    }
}

/// A **threadsafe** and **lock-free** compile time fixed size container. The runtime time fixed size
/// container is called [`Container`].
///
/// **Restriction:** T is not allowed to implement [`Drop`], it must be trivially droppable!
// T is not allowed to implement Drop - must be trivially droppable
#[repr(C)]
#[derive(Debug)]
pub struct FixedSizeContainer<T: Copy + Debug, const CAPACITY: usize> {
    container: Container<T>,
    data: FixedSizeContainerData<T, CAPACITY>,
}

unsafe impl<T: Copy + Debug + ZeroCopySend, const CAPACITY: usize> ZeroCopySend
    for FixedSizeContainer<T, CAPACITY>
{
}

impl<T: Copy + Debug, const CAPACITY: usize> Default for FixedSizeContainer<T, CAPACITY> {
    fn default() -> Self {
        let mut new_self = Self {
            container: unsafe { Container::new_uninit(CAPACITY) },
            data: FixedSizeContainerData::default(),
        };

        unsafe {
            new_self
                .container
                .init(&new_self.data.allocator())
                .expect("All required memory is preallocated.")
        };

        new_self
    }
}

unsafe impl<T: Copy + Debug, const CAPACITY: usize> Send for FixedSizeContainer<T, CAPACITY> {}
unsafe impl<T: Copy + Debug, const CAPACITY: usize> Sync for FixedSizeContainer<T, CAPACITY> {}

impl<T: Copy + Debug, const CAPACITY: usize> FixedSizeContainer<T, CAPACITY> {
    /// Creates a new [`FixedSizeContainer`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the capacity of the container
    pub fn capacity(&self) -> usize {
        self.container.capacity()
    }

    /// Returns true if the container is empty, otherwise false
    pub fn is_empty(&self) -> bool {
        self.container.is_empty()
    }

    /// Adds a new element to the [`FixedSizeContainer`]. If there is no more space available it returns
    /// [`None`], otherwise [`Some`] containing the the index value to the underlying element.
    ///
    /// Must be released with [`FixedSizeContainer::remove()`].
    ///
    /// ```
    /// # extern crate iceoryx2_bb_loggers;
    ///
    /// use iceoryx2_bb_lock_free::mpmc::container::*;
    /// use iceoryx2_bb_lock_free::mpmc::unique_index_set_enums::*;
    ///
    /// const CAPACITY: usize = 139;
    /// let container = FixedSizeContainer::<u128, CAPACITY>::new();
    /// let owner_id = OwnerId::new(91230).unwrap();
    ///
    /// match unsafe { container.add(1234567, owner_id) } {
    ///     Ok((ptr_to_element, index)) => {
    ///         println!("added at index {:?}", index);
    ///         unsafe { container.remove(index, ReleaseMode::Default) };
    ///     },
    ///     Err(_) => println!("container is full"),
    /// };
    ///
    /// ```
    ///
    /// # Safety
    ///
    ///  * Use [`FixedSizeContainer::remove()`] to release the acquired index again. Otherwise,
    ///    the element will leak.
    ///
    pub fn add(
        &self,
        value: T,
        owner_id: OwnerId,
    ) -> Result<(*const T, ContainerHandle), ContainerAddFailure> {
        unsafe { self.container.add(value, owner_id) }
    }

    /// Searches for all elements corresponding to the given owner ID.
    ///
    /// The obtained information can be out of date right after the return of the
    /// function when the item was concurrently removed.
    ///
    /// # Safety
    ///
    ///  * The data can become invalid any time. The user has to ensure that there
    ///    is no invalidation during the lifetime of the data pointer passed to the
    ///    `callback`
    ///
    pub unsafe fn find<F: FnMut(*const T, ContainerHandle) -> CallbackProgression>(
        &self,
        owner_id: OwnerId,
        callback: F,
    ) -> usize {
        unsafe { self.container.find(owner_id, callback) }
    }

    /// Useful in IPC context when an application holding the UniqueIndex has died.
    ///
    /// # Safety
    ///
    ///  * If the UniqueIndex still exists it causes double frees or freeing an index
    ///    which was allocated afterwards
    ///
    pub unsafe fn remove(
        &self,
        handle: ContainerHandle,
        mode: ReleaseMode,
    ) -> Result<ReleaseState, ContainerRemoveError> {
        unsafe { self.container.remove(handle, mode) }
    }

    /// Returns [`ContainerState`] which contains all elements of this container. Be aware that
    /// this state can be out of date as soon as it is returned from this function.
    pub fn get_state(&self) -> ContainerState<T> {
        unsafe { self.container.get_state() }
    }

    /// Syncs the [`ContainerState`] with the current state of the [`FixedSizeContainer`].
    /// If the state has changed it returns true, otherwise false.
    ///
    /// ```
    /// # extern crate iceoryx2_bb_loggers;
    ///
    /// use iceoryx2_bb_lock_free::mpmc::container::*;
    ///
    /// let container = FixedSizeContainer::<u128, 128>::new();
    ///
    /// let mut state = container.get_state();
    ///
    /// if unsafe { container.update_state(&mut state) } {
    ///     println!("container has changed");
    /// } else {
    ///     println!("no container changes");
    /// }
    /// ```
    ///
    /// # Safety
    ///
    ///  * Ensure that the input argument `previous_state` was acquired by the same [`Container`]
    ///    with [`Container::get_state()`].
    ///
    pub unsafe fn update_state(&self, previous_state: &mut ContainerState<T>) -> bool {
        unsafe { self.container.update_state(previous_state) }
    }

    /// Recovers and releases all entries the dead [`OwnerId`] owned.
    ///
    /// # Safety
    ///
    ///  * All existing [`ContainerHandle`] that belong to the [`OwnerId`] must never be removed with
    ///    [`Container::remove()`] otherwise we corrupt the state.
    ///
    pub unsafe fn recover<F: FnMut(T) -> bool>(
        &self,
        dead_owner_id: OwnerId,
        predicate: F,
        mode: ReleaseMode,
    ) -> ReleaseState {
        unsafe { self.container.recover(dead_owner_id, predicate, mode) }
    }

    /// Returns true if the container is locked, otherwise false.
    /// If the [`Container`] is locked no more elements can be added to it.
    pub fn is_locked(&self) -> bool {
        self.container.is_locked()
    }
}
