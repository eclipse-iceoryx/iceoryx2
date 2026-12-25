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

#![allow(non_camel_case_types, non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use crate::posix::types::*;
extern crate alloc;
use alloc::borrow::ToOwned;
use alloc::ffi::CString;

pub unsafe fn proc_pidpath(pid: pid_t, buffer: *mut c_char, buffer_len: size_t) -> isize {
    let path = if pid == unsafe { crate::internal::getpid() } {
        c"/proc/self/exefile".to_owned()
    } else {
        CString::new(alloc::format!("/proc/{pid}/exefile")).expect("String without 0 bytes")
    };

    // Open the file and read the contents (on QNX, this file is NOT a symlink)
    let fd = unsafe { crate::posix::open(path.as_ptr().cast(), crate::posix::O_RDONLY as _) };
    if fd < 0 {
        return -1;
    }
    let bytes_read = unsafe { crate::posix::read(fd, buffer.cast(), buffer_len) };
    if bytes_read < 0 {
        return -1;
    }
    unsafe {
        crate::posix::close(fd);
    }

    // Do not include the null terminator
    bytes_read - 1 as isize
}

pub unsafe fn sysconf(name: int) -> long {
    unsafe { crate::internal::sysconf(name) }
}

pub unsafe fn pathconf(path: *const c_char, name: int) -> long {
    unsafe { crate::internal::pathconf(path, name) }
}

pub unsafe fn getpid() -> pid_t {
    unsafe { crate::internal::getpid() }
}

pub unsafe fn gethostpid() -> pid_t {
    unsafe { crate::internal::getpid() }
}

pub unsafe fn getppid() -> pid_t {
    unsafe { crate::internal::getppid() }
}

pub unsafe fn dup(fildes: int) -> int {
    unsafe { crate::internal::dup(fildes) }
}

pub unsafe fn close(fd: int) -> int {
    unsafe { crate::internal::close(fd) }
}

pub unsafe fn read(fd: int, buf: *mut void, count: size_t) -> ssize_t {
    unsafe { crate::internal::read(fd, buf, count) }
}

pub unsafe fn write(fd: int, buf: *const void, count: size_t) -> ssize_t {
    unsafe { crate::internal::write(fd, buf, count) }
}

pub unsafe fn access(pathname: *const c_char, mode: int) -> int {
    unsafe { crate::internal::access(pathname, mode) }
}

pub unsafe fn unlink(pathname: *const c_char) -> int {
    unsafe { crate::internal::unlink(pathname) }
}

pub unsafe fn lseek(fd: int, offset: off_t, whence: int) -> off_t {
    unsafe { internal::lseek(fd, offset, whence) }
}

pub unsafe fn getuid() -> uid_t {
    unsafe { crate::internal::getuid() }
}

pub unsafe fn getgid() -> gid_t {
    unsafe { crate::internal::getgid() }
}

pub unsafe fn rmdir(pathname: *const c_char) -> int {
    unsafe { crate::internal::rmdir(pathname) }
}

pub unsafe fn ftruncate(fd: int, length: off_t) -> int {
    unsafe { internal::ftruncate(fd, length) }
}

pub unsafe fn chown(path: *const c_char, owner: uid_t, group: gid_t) -> int {
    unsafe { crate::internal::chown(path, owner, group) }
}

pub unsafe fn fchown(fd: int, owner: uid_t, group: gid_t) -> int {
    unsafe { crate::internal::fchown(fd, owner, group) }
}

pub unsafe fn fsync(fd: int) -> int {
    unsafe { crate::internal::fsync(fd) }
}

#[cfg(target_pointer_width = "32")]
mod internal {
    use super::*;

    pub unsafe fn lseek(fd: int, offset: off_t, whence: int) -> off_t {
        crate::internal::lseek(fd, offset, whence)
    }
    pub unsafe fn ftruncate(fd: int, length: off_t) -> int {
        crate::internal::ftruncate(fd, length)
    }
}

#[cfg(target_pointer_width = "64")]
mod internal {
    use super::*;

    pub unsafe fn lseek(fd: int, offset: off_t, whence: int) -> off_t {
        unsafe { crate::internal::lseek64(fd, offset, whence) }
    }
    pub unsafe fn ftruncate(fd: int, length: off_t) -> int {
        unsafe { crate::internal::ftruncate64(fd, length) }
    }
}

/// Atomically publish a file without replacing an existing destination.
pub unsafe fn rename_noreplace(oldpath: *const c_char, newpath: *const c_char) -> int {
    unsafe {
        if crate::internal::link(oldpath, newpath) != 0 {
            return -1;
        }
        // Publication has succeeded. A failed unlink leaves only a private
        // staging name; it must not make the caller delete the published file.
        let _ = crate::internal::unlink(oldpath);
        0
    }
}
