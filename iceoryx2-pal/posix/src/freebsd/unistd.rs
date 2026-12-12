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

#![allow(non_camel_case_types, non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use crate::posix::types::*;

pub unsafe fn proc_pidpath(pid: pid_t, buffer: *mut c_char, buffer_len: size_t) -> isize {
    unsafe {
        let proc = internal::kinfo_getproc(pid);
        let comm_len = libc::strlen((*proc).ki_comm.as_ptr());
        if !proc.is_null() && comm_len <= buffer_len as _ {
            libc::strncpy(buffer.cast(), (*proc).ki_comm.as_ptr(), buffer_len as _);
            libc::free(proc.cast());
            return comm_len as _;
        }

        -1
    }
}

pub unsafe fn sysconf(name: int) -> long {
    unsafe { libc::sysconf(name) }
}

pub unsafe fn pathconf(path: *const c_char, name: int) -> long {
    unsafe { libc::pathconf(path, name) }
}

pub unsafe fn getpid() -> pid_t {
    unsafe { libc::getpid() }
}

pub unsafe fn gethostpid() -> pid_t {
    unsafe { libc::getpid() }
}

pub unsafe fn getppid() -> pid_t {
    unsafe { libc::getppid() }
}

pub unsafe fn dup(fildes: int) -> int {
    unsafe { libc::dup(fildes) }
}

pub unsafe fn close(fd: int) -> int {
    unsafe { libc::close(fd) }
}

pub unsafe fn read(fd: int, buf: *mut void, count: size_t) -> ssize_t {
    unsafe { libc::read(fd, buf, count) }
}

pub unsafe fn write(fd: int, buf: *const void, count: size_t) -> ssize_t {
    unsafe { libc::write(fd, buf, count) }
}

pub unsafe fn access(pathname: *const c_char, mode: int) -> int {
    unsafe { libc::access(pathname, mode) }
}

pub unsafe fn unlink(pathname: *const c_char) -> int {
    unsafe { libc::unlink(pathname) }
}

pub unsafe fn lseek(fd: int, offset: off_t, whence: int) -> off_t {
    unsafe { libc::lseek(fd, offset, whence) }
}

pub unsafe fn getuid() -> uid_t {
    unsafe { libc::getuid() }
}

pub unsafe fn getgid() -> gid_t {
    unsafe { libc::getgid() }
}

pub unsafe fn rmdir(pathname: *const c_char) -> int {
    unsafe { libc::rmdir(pathname) }
}

pub unsafe fn ftruncate(fd: int, length: off_t) -> int {
    unsafe { libc::ftruncate(fd, length) }
}

pub unsafe fn chown(path: *const c_char, owner: uid_t, group: gid_t) -> int {
    unsafe { libc::chown(path, owner, group) }
}

pub unsafe fn fchown(fd: int, owner: uid_t, group: gid_t) -> int {
    unsafe { libc::fchown(fd, owner, group) }
}

pub unsafe fn fsync(fd: int) -> int {
    unsafe { libc::fsync(fd) }
}

mod internal {
    unsafe extern "C" {
        pub fn kinfo_getproc(pid: libc::c_int) -> *mut libc::kinfo_proc;
    }
}

/// Atomically publish a file without replacing an existing destination.
pub unsafe fn rename_noreplace(oldpath: *const c_char, newpath: *const c_char) -> int {
    unsafe {
        if libc::link(oldpath, newpath) != 0 {
            return -1;
        }
        // Publication has succeeded. A failed unlink leaves only a private
        // staging name; it must not make the caller delete the published file.
        let _ = libc::unlink(oldpath);
        0
    }
}
