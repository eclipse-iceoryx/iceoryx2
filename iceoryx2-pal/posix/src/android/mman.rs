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

#![allow(non_camel_case_types)]
#![allow(clippy::missing_safety_doc)]

use crate::posix::{Errno, types::*};
use alloc::ffi::CString;
use core::ffi::CStr;

// Android has no POSIX shm namespace. Use named, MAP_SHARED-capable files in an
// explicitly configured private directory. Set this before starting IPC threads.
// Each participating process must use the same directory and Android UID.
fn shm_directory() -> int {
    let directory = match std::env::var("IOX2_ANDROID_SHM_DIRECTORY") {
        Ok(value) if value.starts_with('/') => value,
        _ => {
            Errno::set(Errno::EINVAL);
            return -1;
        }
    };
    let Ok(directory) = CString::new(directory) else {
        Errno::set(Errno::EINVAL);
        return -1;
    };
    let fd = unsafe {
        libc::open(
            directory.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return fd;
    }
    let mut status = unsafe { core::mem::zeroed::<libc::stat>() };
    if unsafe { libc::fstat(fd, &mut status) } != 0 {
        close_preserving_errno(fd);
        return -1;
    }
    if status.st_uid != unsafe { libc::geteuid() } || status.st_mode & 0o077 != 0 {
        unsafe { libc::close(fd) };
        Errno::set(Errno::EACCES);
        return -1;
    }
    fd
}

fn close_preserving_errno(fd: int) {
    let error = unsafe { *libc::__errno() };
    unsafe {
        libc::close(fd);
        *libc::__errno() = error;
    }
}

unsafe fn shm_name(name: *const c_char) -> Option<CString> {
    if name.is_null() {
        Errno::set(Errno::EINVAL);
        return None;
    }
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    let bytes = bytes.strip_prefix(b"/").unwrap_or(bytes);
    if bytes.is_empty() || bytes == b"." || bytes == b".." || bytes.contains(&b'/') {
        Errno::set(Errno::EINVAL);
        return None;
    }
    if bytes.len() > 255 {
        Errno::set(Errno::ENAMETOOLONG);
        return None;
    }
    Some(CString::new(bytes).expect("CStr contains no interior null"))
}

pub unsafe fn mlock(addr: *const void, len: size_t) -> int {
    unsafe { libc::mlock(addr, len) }
}

pub unsafe fn munlock(addr: *const void, len: size_t) -> int {
    unsafe { libc::munlock(addr, len) }
}

pub unsafe fn mlockall(flags: int) -> int {
    unsafe { libc::mlockall(flags) }
}

pub unsafe fn munlockall() -> int {
    unsafe { libc::munlockall() }
}

pub unsafe fn shm_open(name: *const c_char, oflag: int, mode: mode_t) -> int {
    let Some(name) = (unsafe { shm_name(name) }) else {
        return -1;
    };
    let directory = shm_directory();
    if directory < 0 {
        return -1;
    }
    let fd = unsafe {
        libc::openat(
            directory,
            name.as_ptr(),
            oflag | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            mode,
        )
    };
    close_preserving_errno(directory);
    if fd < 0 {
        return fd;
    }
    let mut status = unsafe { core::mem::zeroed::<libc::stat>() };
    if unsafe { libc::fstat(fd, &mut status) } != 0 {
        close_preserving_errno(fd);
        return -1;
    }
    if status.st_mode & libc::S_IFMT != libc::S_IFREG || status.st_uid != unsafe { libc::geteuid() }
    {
        unsafe { libc::close(fd) };
        Errno::set(Errno::EACCES);
        return -1;
    }
    fd
}

pub unsafe fn shm_unlink(name: *const c_char) -> int {
    let Some(name) = (unsafe { shm_name(name) }) else {
        return -1;
    };
    let directory = shm_directory();
    if directory < 0 {
        return -1;
    }
    let result = unsafe { libc::unlinkat(directory, name.as_ptr(), 0) };
    close_preserving_errno(directory);
    result
}

pub unsafe fn shm_list() -> Vec<[i8; 256]> {
    let mut result = vec![];
    let fd = shm_directory();
    if fd < 0 {
        return result;
    }
    let dir = unsafe { libc::fdopendir(fd) };
    if dir.is_null() {
        close_preserving_errno(fd);
        return result;
    }

    loop {
        let entry = unsafe { libc::readdir(dir) };
        if entry.is_null() {
            break;
        }
        let mut temp = [0i8; 256];
        for (i, c) in temp.iter_mut().enumerate() {
            unsafe {
                *c = (*entry).d_name[i] as _;
                if (*entry).d_name[i] == 0 {
                    break;
                }
            }
        }

        // skip empty names
        if temp[0] == 0 ||
        // skip dot (for current dir)
        temp[0] as u8 == b'.' && temp[1] == 0 ||
        // skip  dot dot (for parent dir)
        temp[0] as u8 == b'.' && temp[1] as u8 == b'.' && temp[2] == 0
        {
            continue;
        }

        result.push(temp);
    }
    unsafe {
        libc::closedir(dir);
    }

    result
}

pub unsafe fn mmap(
    addr: *mut void,
    len: size_t,
    prot: int,
    flags: int,
    fd: int,
    off: off_t,
) -> *mut void {
    unsafe { libc::mmap(addr, len, prot, flags, fd, off) }
}

pub unsafe fn munmap(addr: *mut void, len: size_t) -> int {
    unsafe { libc::munmap(addr, len) }
}

pub unsafe fn mprotect(addr: *mut void, len: size_t, prot: int) -> int {
    unsafe { libc::mprotect(addr, len, prot) }
}
