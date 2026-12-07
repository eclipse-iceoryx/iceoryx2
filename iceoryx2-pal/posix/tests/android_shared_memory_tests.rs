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

#[cfg(target_os = "android")]
pub mod android {
    type Result<T> = core::result::Result<T, Box<dyn core::error::Error>>;
    macro_rules! ensure { ($condition:expr, $($message:tt)*) => { if !$condition { return Err(format!($($message)*).into()); } }; }
    use iceoryx2_pal_posix::posix::{shm_list, shm_open, shm_unlink};
    use std::ffi::CString;

    pub fn run(args: &[String]) -> Result<()> {
        let name = CString::new(format!("/emidi_shm_test_{}", std::process::id()))?;
        if args[1] == "shm-reject-root" {
            unsafe {
                ensure!(
                    shm_open(name.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600) == -1
                        && *libc::__errno() == libc::EACCES,
                    "nonprivate directory rejected"
                );
            }
            return Ok(());
        }
        if args[1] == "shm-child" {
            let name = CString::new(args[2].as_str())?;
            unsafe {
                let fd = shm_open(name.as_ptr(), libc::O_RDWR, 0);
                ensure!(fd >= 0, "child open: {}", std::io::Error::last_os_error());
                let map = libc::mmap(
                    std::ptr::null_mut(),
                    4096,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd,
                    0,
                );
                ensure!(map != libc::MAP_FAILED, "child mmap");
                ensure!(*(map as *const u64) == 42, "child sees parent write");
                *(map as *mut u64) = 99;
                libc::munmap(map, 4096);
                libc::close(fd);
            }
            return Ok(());
        }
        ensure!(args[1] == "shm-test", "unknown shm test mode");
        {
            use std::os::unix::fs::PermissionsExt;
            let insecure = std::path::PathBuf::from(std::env::var("IOX2_ANDROID_SHM_DIRECTORY")?)
                .join(format!("insecure_{}", std::process::id()));
            std::fs::create_dir(&insecure)?;
            std::fs::set_permissions(&insecure, std::fs::Permissions::from_mode(0o755))?;
            let status = std::process::Command::new(std::env::current_exe()?)
                .arg("shm-reject-root")
                .env("IOX2_ANDROID_SHM_DIRECTORY", &insecure)
                .status()?;
            std::fs::remove_dir(&insecure)?;
            ensure!(status.success(), "directory permissions checked");
        }
        unsafe {
            let fd = shm_open(
                name.as_ptr(),
                libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
                0o600,
            );
            ensure!(fd >= 0, "create: {}", std::io::Error::last_os_error());
            ensure!(
                libc::fcntl(fd, libc::F_GETFD) & libc::FD_CLOEXEC != 0,
                "close on exec"
            );
            ensure!(
                shm_open(
                    name.as_ptr(),
                    libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
                    0o600
                ) == -1
                    && *libc::__errno() == libc::EEXIST,
                "exclusive create"
            );
            ensure!(libc::ftruncate(fd, 4096) == 0, "truncate");
            let map = libc::mmap(
                std::ptr::null_mut(),
                4096,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                0,
            );
            ensure!(map != libc::MAP_FAILED, "parent mmap");
            *(map as *mut u64) = 42;
            ensure!(
                std::process::Command::new(std::env::current_exe()?)
                    .arg("shm-child")
                    .arg(name.to_str()?)
                    .status()?
                    .success(),
                "child process"
            );
            ensure!(*(map as *const u64) == 99, "parent sees child write");
            let listed = shm_list().iter().any(|entry| {
                std::ffi::CStr::from_ptr(entry.as_ptr().cast()).to_bytes() == &name.as_bytes()[1..]
            });
            ensure!(listed, "shared-memory enumeration");
            for invalid in ["", "/", "..", "/../escape", "a/b", "//escape"] {
                let invalid = CString::new(invalid)?;
                ensure!(
                    shm_open(invalid.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600) == -1
                        && *libc::__errno() == libc::EINVAL,
                    "invalid name rejected"
                );
            }
            let directory = std::env::var("IOX2_ANDROID_SHM_DIRECTORY")?;
            let link = format!("{directory}/emidi_link_{}", std::process::id());
            std::os::unix::fs::symlink("/dev/null", &link)?;
            let link_name = CString::new(format!("/emidi_link_{}", std::process::id()))?;
            ensure!(
                shm_open(link_name.as_ptr(), libc::O_RDWR, 0) == -1
                    && *libc::__errno() == libc::ELOOP,
                "symlink rejected"
            );
            std::fs::remove_file(link)?;
            ensure!(shm_unlink(name.as_ptr()) == 0, "unlink");
            ensure!(
                shm_open(name.as_ptr(), libc::O_RDWR, 0) == -1 && *libc::__errno() == libc::ENOENT,
                "unlinked name unavailable"
            );
            ensure!(*(map as *const u64) == 99, "mapping survives unlink");
            ensure!(
                shm_unlink(name.as_ptr()) == -1 && *libc::__errno() == libc::ENOENT,
                "unlink errno preserved"
            );
            libc::munmap(map, 4096);
            libc::close(fd);
        }
        println!(
            "PASS Android shared memory: cross-process mapping, exclusive create, enumeration, unlink lifetime, invalid names, symlink rejection, CLOEXEC"
        );
        Ok(())
    }
}

fn main() -> core::result::Result<(), Box<dyn core::error::Error>> {
    #[cfg(target_os = "android")]
    {
        let mut args: Vec<String> = std::env::args().collect();
        if args.len() == 1 {
            args.push("shm-test".into());
        }
        android::run(&args)?;
    }
    Ok(())
}
