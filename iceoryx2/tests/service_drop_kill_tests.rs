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

// This test needs to run in a separate binary since it forks a child process.
// `Process::unique_id()` is cached, so when an earlier test in the same binary already used
// iceoryx2, the child gets the same id as the parent and the service cannot be created again.

extern crate iceoryx2_bb_loggers;

iceoryx2_bb_testing::test_harness!();

#[cfg(target_os = "linux")]
mod service_drop_kill {
    use core::ffi::{CStr, c_char, c_int, c_void};

    use iceoryx2::prelude::*;
    use iceoryx2::testing::*;
    use iceoryx2_bb_concurrency::atomic::{AtomicBool, Ordering};
    use iceoryx2_bb_posix::process::Process;
    use iceoryx2_bb_posix::signal::Signal;
    use iceoryx2_bb_testing::assert_that;
    use iceoryx2_bb_testing_macros::test;

    static KILL_BEFORE_DYNAMIC_REMOVAL: AtomicBool = AtomicBool::new(false);

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn shm_unlink(name: *const c_char) -> c_int {
        let is_dynamic = unsafe { CStr::from_ptr(name) }
            .to_bytes()
            .ends_with(b".dynamic");
        if is_dynamic && KILL_BEFORE_DYNAMIC_REMOVAL.load(Ordering::Relaxed) {
            Process::from_self().send_signal(Signal::Kill).ok();
        }
        let real = unsafe { libc::dlsym(libc::RTLD_NEXT, c"shm_unlink".as_ptr()) };
        let real = unsafe {
            core::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const c_char) -> c_int>(real)
        };
        unsafe { real(name) }
    }

    #[test]
    pub fn service_can_be_created_after_the_owner_was_killed_while_removing_it() {
        let config = generate_isolated_config();
        let name = generate_service_name();

        let child = unsafe { libc::fork() };
        if child == 0 {
            let node = NodeBuilder::new()
                .config(&config)
                .create::<ipc::Service>()
                .unwrap();
            let service = node
                .service_builder(&name)
                .publish_subscribe::<u64>()
                .create()
                .unwrap();
            KILL_BEFORE_DYNAMIC_REMOVAL.store(true, Ordering::Relaxed);
            drop(service);
            unsafe { libc::_exit(0) };
        }

        let mut status = 0;
        unsafe { libc::waitpid(child, &mut status, 0) };
        assert_that!(libc::WIFSIGNALED(status), eq true);
        assert_that!(libc::WTERMSIG(status), eq libc::SIGKILL);

        let node = NodeBuilder::new()
            .config(&config)
            .create::<ipc::Service>()
            .unwrap();
        let service = node
            .service_builder(&name)
            .publish_subscribe::<u64>()
            .create();

        assert_that!(service, is_ok);
    }
}
