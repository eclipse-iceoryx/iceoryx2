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

// This test needs to run in a separate binary since it forks child processes.
// `Process::unique_id()` is cached, so when an earlier test in the same binary already used it,
// the child gets the same id as the parent and the parent considers the dead child alive.

extern crate iceoryx2_bb_loggers;

iceoryx2_bb_testing::test_harness!();

#[cfg(unix)]
mod process_state_fork {
    use std::io::{Read, pipe};

    use iceoryx2_bb_posix::config::TEST_DIRECTORY;
    use iceoryx2_bb_posix::process_state::*;
    use iceoryx2_bb_posix::testing::create_test_directory;
    use iceoryx2_bb_system_types::file_name::FileName;
    use iceoryx2_bb_testing::assert_that;
    use iceoryx2_bb_testing_macros::test;

    fn wait_for_success(child: libc::pid_t) {
        let mut status = 0;
        assert_that!(unsafe { libc::waitpid(child, &mut status, 0) }, eq child);
        assert_that!(libc::WIFEXITED(status), eq true);
        assert_that!(libc::WEXITSTATUS(status), eq 0);
    }

    #[test]
    pub fn cleaner_stays_locked_for_other_processes_when_its_process_reads_the_state() {
        create_test_directory();
        let file_name = format!("process_state_fork_tests_{}", std::process::id());
        let path = FilePath::from_path_and_file(
            &TEST_DIRECTORY,
            &FileName::new(file_name.as_bytes()).unwrap(),
        )
        .unwrap();

        let dying_process = unsafe { libc::fork() };
        if dying_process == 0 {
            let _guard = ProcessGuardBuilder::new().create(&path).unwrap();
            unsafe { libc::_exit(0) };
        }
        assert_that!(dying_process, gt 0);
        wait_for_success(dying_process);

        let (mut reader, writer) = pipe().unwrap();
        let second_cleaner = unsafe { libc::fork() };
        if second_cleaner == 0 {
            drop(writer);
            reader.read_to_end(&mut Vec::new()).unwrap();
            let is_locked = ProcessCleaner::new(&path).err()
                == Some(ProcessCleanerCreateError::ProcessIsBeingCleanedUpOrCrashedDuringCleanup);
            unsafe { libc::_exit(!is_locked as i32) };
        }
        assert_that!(second_cleaner, gt 0);

        let _cleaner = ProcessCleaner::new(&path).unwrap();
        ProcessMonitor::new(&path).unwrap().state().unwrap();
        drop(writer);

        wait_for_success(second_cleaner);
    }
}
