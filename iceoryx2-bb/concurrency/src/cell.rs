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

use iceoryx2_bb_elementary_traits::placement_default::PlacementDefault;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;

pub use internal::Ref;
pub use internal::RefMut;

#[derive(Default)]
#[repr(transparent)]
pub struct Cell<T: ?Sized>(internal::Cell<T>);

impl<T: Default> PlacementDefault for Cell<T> {
    unsafe fn placement_default(ptr: *mut Self) {
        unsafe {
            ptr.write(Cell::default());
        }
    }
}

#[derive(Debug, Default)]
#[repr(transparent)]
pub struct OnceCell<T>(internal::OnceCell<T>);

impl<T> Cell<T> {
    pub const fn new(value: T) -> Self {
        Self(internal::Cell::new(value))
    }

    pub fn as_ptr(&self) -> *mut T {
        self.0.as_ptr()
    }

    pub fn get(&self) -> T
    where
        T: Copy,
    {
        self.0.get()
    }

    pub fn set(&self, value: T) {
        self.0.set(value)
    }
}

impl<T> OnceCell<T> {
    pub const fn new() -> Self {
        Self(internal::OnceCell::new())
    }

    pub fn get(&self) -> Option<&T> {
        self.0.get()
    }

    pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
        self.0.get_or_init(f)
    }
}

impl<T: Default> PlacementDefault for OnceCell<T> {
    unsafe fn placement_default(ptr: *mut Self) {
        unsafe {
            ptr.write(OnceCell::default());
        }
    }
}

#[derive(Debug, Default)]
#[repr(transparent)]
pub struct RefCell<T>(internal::RefCell<T>);

impl<T> RefCell<T> {
    pub const fn new(value: T) -> Self {
        Self(internal::RefCell::new(value))
    }

    pub fn borrow(&self) -> Ref<'_, T> {
        self.0.borrow()
    }

    pub fn borrow_mut(&self) -> RefMut<'_, T> {
        self.0.borrow_mut()
    }
}

impl<T: Default> PlacementDefault for RefCell<T> {
    unsafe fn placement_default(ptr: *mut Self) {
        unsafe {
            ptr.write(RefCell::default());
        }
    }
}

#[derive(Debug, Default)]
#[repr(transparent)]
pub struct UnsafeCell<T>(internal::UnsafeCell<T>);

impl<T> UnsafeCell<T> {
    #[cfg(not(loom))]
    pub const fn new(value: T) -> Self {
        Self(internal::UnsafeCell::new(value))
    }

    // loom does not provide const-initialization for its cells
    #[cfg(loom)]
    pub fn new(value: T) -> Self {
        Self(internal::UnsafeCell::new(value))
    }

    #[cfg(not(loom))]
    pub fn get(&self) -> *mut T {
        self.0.get()
    }

    /// Under loom, every call is recorded as a mutable access, so loom
    /// reports any access to the same cell that is not ordered by a
    /// happens-before relationship. The access is recorded when `get()` is
    /// called and ends before the pointer is used, so callers must not
    /// perform a synchronization operation between `get()` and the access.
    #[cfg(loom)]
    pub fn get(&self) -> *mut T {
        unsafe { self.0.get_mut().deref() as *mut T }
    }

    #[cfg(not(loom))]
    pub fn get_mut(&mut self) -> &mut T {
        self.0.get_mut()
    }

    #[cfg(loom)]
    pub fn get_mut(&mut self) -> &mut T {
        unsafe { &mut *(self.0.get_mut().deref() as *mut T) }
    }
}

impl<T: Default> PlacementDefault for UnsafeCell<T> {
    unsafe fn placement_default(ptr: *mut Self) {
        unsafe {
            ptr.write(UnsafeCell::default());
        }
    }
}

unsafe impl<T: ZeroCopySend> ZeroCopySend for UnsafeCell<T> {}

mod internal {
    pub use iceoryx2_pal_concurrency_sync::cell::Cell;
    pub use iceoryx2_pal_concurrency_sync::cell::OnceCell;
    pub use iceoryx2_pal_concurrency_sync::cell::Ref;
    pub use iceoryx2_pal_concurrency_sync::cell::RefCell;
    pub use iceoryx2_pal_concurrency_sync::cell::RefMut;
    #[cfg(not(loom))]
    pub use iceoryx2_pal_concurrency_sync::cell::UnsafeCell;
    #[cfg(loom)]
    pub use loom::cell::UnsafeCell;
}
