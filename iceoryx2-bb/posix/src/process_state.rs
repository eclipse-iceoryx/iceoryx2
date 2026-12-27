// Copyright (c) 2024 Contributors to the Eclipse Foundation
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

//! Process monitoring via holding a file lock of a specific file. If the process crashes the
//! lock will be released by the operating system and another process can detect the crash. If the
//! process shutdowns correctly the file is removed and another process detects the clean shutdown.
//!
//! # Example
//!
//! ## Application (That Shall Be Monitored)
//!
//! ```
//! # extern crate iceoryx2_bb_loggers;
//!
//! use iceoryx2_bb_posix::process_state::*;
//!
//! let process_state_path = FilePath::new(b"process_state_file").unwrap();
//!
//! // monitoring is enabled as soon as the guard object is created
//! let guard = match ProcessGuardBuilder::new().create(&process_state_path) {
//!     Ok(guard) => guard,
//!     Err(ProcessGuardCreateError::AlreadyExists) => {
//!         // process is dead and we have to cleanup all resources
//!         match ProcessCleaner::new(&process_state_path) {
//!             Ok(cleaner) => {
//!                 // we own the stale resources and have to remove them
//!                 // as soon as the guard goes out of scope the process state file is removed
//!                 drop(cleaner);
//!
//!                 match ProcessGuardBuilder::new().create(&process_state_path) {
//!                     Ok(guard) => guard,
//!                     Err(_) => {
//!                         panic!("Perform here some error handling");
//!                     }
//!                 }
//!             }
//!             Err(ProcessCleanerCreateError::OwnedByAnotherProcess) => {
//!                 // cool, someone else has instantiated it and is already cleaning up all resources
//!                 // wait a bit and try again
//!                 std::thread::sleep(core::time::Duration::from_millis(500));
//!                 match ProcessGuardBuilder::new().create(&process_state_path) {
//!                     Ok(guard) => guard,
//!                     Err(_) => {
//!                         panic!("Perform here some error handling");
//!                     }
//!                 }
//!             }
//!             Err(_) => {
//!                 panic!("Perform here some error handling");
//!             }
//!         }
//!     }
//!     Err(_) => {
//!         panic!("Perform here some error handling");
//!     }
//! };
//!
//! // normal application code
//!
//! // stop monitoring
//! drop(guard);
//! ```
//!
//! ## Watchdog (Process That Monitors The State Of Other Processes)
//!
//! ```
//! # extern crate iceoryx2_bb_loggers;
//!
//! use iceoryx2_bb_posix::process_state::*;
//!
//! let process_state_path = FilePath::new(b"process_state_file").unwrap();
//!
//! let mut monitor = ProcessMonitor::new(&process_state_path).expect("");
//!
//! match monitor.state().expect("") {
//!     // Process is alive and well
//!     ProcessState::Alive => (),
//!
//!     // The process state file is created, this state should persist only a very small
//!     // fraction of time
//!     ProcessState::Starting => (),
//!
//!     // Process died, we have to inform other interested parties and maybe cleanup some
//!     // resources
//!     ProcessState::Dead => {
//!         // monitored process terminated abnormally, perform cleanup
//!
//!         match ProcessCleaner::new(&process_state_path) {
//!             Ok(guard) => {
//!                 // we own the old resources of the abnormally terminated process
//!                 // this is the place where we remove them
//!             }
//!             Err(ProcessCleanerCreateError::OwnedByAnotherProcess) => {
//!                 // Some other process is cleaning up all resources
//!             }
//!             Err(e) => {
//!                 // custom error handling
//!             },
//!         };
//!     },
//!     ProcessState::CleaningUp => (),
//!     // The monitored process does not exist, maybe it did not yet start or already performed
//!     // a clean shutdown.
//!     ProcessState::DoesNotExist => (),
//! }
//! ```
//!
//! ## Cleanup (Process That Removes Stale Resources)
//!
//! ```
//! # extern crate iceoryx2_bb_loggers;
//!
//! use iceoryx2_bb_posix::process_state::*;
//!
//! let process_state_path = FilePath::new(b"process_state_file").unwrap();
//!
//! match ProcessCleaner::new(&process_state_path) {
//!     Ok(_guard) => {
//!         // we own the stale resources and have to remove them
//!         // as soon as the _guard goes out of scope the process state file is removed
//!     }
//!     Err(ProcessCleanerCreateError::OwnedByAnotherProcess) => {
//!         // cool, someone else has instantiated it and is already cleaning up all resources
//!     }
//!     Err(_) => (),
//! }
//! ```

use alloc::collections::BTreeMap;
use alloc::format;
use core::fmt::Debug;
use core::ptr::NonNull;
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_elementary_traits::zeroable::Zeroable;

pub use iceoryx2_bb_container::semantic_string::SemanticString;
pub use iceoryx2_bb_system_types::file_path::FilePath;

use crate::{
    access_mode::AccessMode,
    directory::{Directory, DirectoryCreateError},
    file::{File, FileBuilder, FileCreationError, FileOpenError, FileRemoveError, FileStatError},
    file_descriptor::{
        FileDescriptorManagement, FileGetLockStateError, FileTryLockError, LockType,
    },
    metadata::{Metadata, MetadataFromPathError},
    mutex::{Handle, Mutex, MutexBuilder, MutexHandle},
    permission::Permission,
    process::{Process, UniqueProcessId},
    unix_datagram_socket::CreationMode,
};
use iceoryx2_bb_concurrency::{
    atomic::{AtomicBool, Ordering},
    lazy_lock::LazyLock,
};
use iceoryx2_bb_container::semantic_string::SemanticStringError;
use iceoryx2_bb_elementary::enum_gen;
use iceoryx2_log::{fail, fatal_panic, trace, warn};

// Process liveness depends only on exclusive locks. Shared probes do not
// conflict with each other on Windows, where F_GETLK briefly acquires a lock.
fn has_write_lock(file: &File) -> Result<bool, FileGetLockStateError> {
    use crate::file_descriptor::FileDescriptorBased;
    use iceoryx2_pal_posix::posix::{self, Errno, MemZeroedStruct};

    let mut state = posix::flock::new_zeroed();
    state.l_type = posix::F_RDLCK as _;
    state.l_whence = posix::SEEK_SET as _;
    if unsafe {
        posix::fcntl(
            file.file_descriptor().native_handle(),
            posix::F_GETLK,
            &mut state,
        )
    } == -1
    {
        return Err(match Errno::get() {
            Errno::EINTR => FileGetLockStateError::InterruptedBySignal,
            error => FileGetLockStateError::UnknownError(error as i32),
        });
    }
    match state.l_type as i32 {
        posix::F_UNLCK | posix::F_RDLCK => Ok(false),
        posix::F_WRLCK => Ok(true),
        _ => Err(FileGetLockStateError::UnknownError(0)),
    }
}

const INIT_PERMISSION: Permission = Permission::OWNER_WRITE;
const OWNER_LOCK_SUFFIX: &[u8] = b"_owner_lock";
const CONTEXT_SUFFIX: &[u8] = b"_context";

#[derive(Debug)]
struct ProcessStateTracker {
    state: ProcessState,
    owned_by_process: bool,
}

static PROCESS_STATE_TRACKING_MTX_HANDLE: LazyLock<
    MutexHandle<BTreeMap<FilePath, ProcessStateTracker>>,
> = LazyLock::new(MutexHandle::new);
static PROCESS_STATE_TRACKING: LazyLock<
    Mutex<'static, 'static, BTreeMap<FilePath, ProcessStateTracker>>,
> = LazyLock::new(
    || fatal_panic!(from "PROCESS_STATE_TRACKING", when MutexBuilder::new().is_interprocess_capable(false).create(BTreeMap::new(), &PROCESS_STATE_TRACKING_MTX_HANDLE), "Failed to create global process state tracker"),
);

struct TrackerGuard<'a> {
    state: &'a mut BTreeMap<FilePath, ProcessStateTracker>,
    path: &'a FilePath,
    has_ownership: AtomicBool,
}

impl<'a> Drop for TrackerGuard<'a> {
    fn drop(&mut self) {
        if self.has_ownership.load(Ordering::Relaxed) {
            self.state.remove(self.path);
        } else if let Some(entry) = self.state.get(self.path)
            && !entry.owned_by_process
        {
            self.state.remove(self.path);
        }
    }
}

impl<'a> TrackerGuard<'a> {
    fn new_alive(
        path: &'a FilePath,
        state: &'a mut BTreeMap<FilePath, ProcessStateTracker>,
    ) -> Result<Self, ProcessGuardCreateError> {
        if state.contains_key(path) {
            return Err(ProcessGuardCreateError::AlreadyExists);
        }

        state.entry(*path).or_insert_with(|| ProcessStateTracker {
            state: ProcessState::Alive,
            owned_by_process: true,
        });

        Ok(Self {
            state,
            path,
            has_ownership: AtomicBool::new(true),
        })
    }

    fn new_cleaning_up(
        path: &'a FilePath,
        state: &'a mut BTreeMap<FilePath, ProcessStateTracker>,
    ) -> Result<Self, ProcessCleanerCreateError> {
        match state.get_mut(path) {
            None => {
                state.entry(*path).or_insert_with(|| ProcessStateTracker {
                    state: ProcessState::CleaningUp,
                    owned_by_process: false,
                });
                Ok(Self {
                    state,
                    path,
                    has_ownership: AtomicBool::new(true),
                })
            }
            Some(v) => match &mut v.state {
                ProcessState::Alive => Err(ProcessCleanerCreateError::ProcessIsStillAlive),
                ProcessState::CleaningUp => {
                    Err(ProcessCleanerCreateError::ProcessIsBeingCleanedUpOrCrashedDuringCleanup)
                }
                ProcessState::Starting => Err(
                    ProcessCleanerCreateError::ProcessIsInitializedOrCrashedDuringInitialization,
                ),
                ProcessState::Dead => Ok(Self {
                    state,
                    path,
                    has_ownership: AtomicBool::new(true),
                }),
                ProcessState::DoesNotExist => {
                    fatal_panic!(from "TrackerGuard::new_cleaning_up()",
                            "This should never happen! Process state tracker of non-existing process state was not removed.");
                }
            },
        }
    }

    fn acquire_ownership(&self) {
        self.has_ownership.store(true, Ordering::Relaxed);
    }

    fn release_ownership(&self) {
        self.has_ownership.store(false, Ordering::Relaxed);
    }

    fn new(path: &'a FilePath, state: &'a mut BTreeMap<FilePath, ProcessStateTracker>) -> Self {
        Self {
            state,
            path,
            has_ownership: AtomicBool::new(true),
        }
    }
}

/// Defines the current state of a process.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ProcessState {
    Alive,
    Dead,
    DoesNotExist,
    Starting,
    CleaningUp,
}

enum_gen! {
    /// Defines all errors that can occur when a new [`ProcessGuard`] is created.
    ProcessGuardCreateError
  entry:
    InsufficientPermissions,
    IsDirectory,
    InvalidDirectory,
    AlreadyExists,
    NoSpaceLeft,
    ReadOnlyFilesystem,
    ContractViolation,
    Interrupt,
    InvalidCleanerPathName,
    FailedToWriteUniqueProcessIdIntoContextFile,
    FailedToAcquireUniqueProcessId,
    SystemCorrupted,
    UnknownError(i32)
}

enum_gen! { ProcessGuardLockError
  entry:
    OwnedByAnotherProcess,
    FailedToAcquireStateFileMetaData,
    FileRemovedFromFileSystem,
    Interrupt,
    UnknownError(i32)
}

enum_gen! {
    /// Defines all errors that can occur when a stale [`ProcessGuard`] is removed.
    ProcessGuardRemoveError
  entry:
    InsufficientPermissions,
    Interrupt,
    OwnedByAnotherProcess,
    InvalidCleanerPathName,
    UnknownError(i32)
  mapping:
    FileRemoveError
}

enum_gen! {
    /// Defines all errors that can occur when a new [`ProcessMonitor`] is created.
    ProcessMonitorCreateError
  entry:
    InvalidCleanerPathName
}

enum_gen! {
    /// Defines all errors that can occur when a new [`ProcessMonitor`] opens a management file.
    ProcessMonitorOpenError
  entry:
    InsufficientPermissions,
    Interrupt,
    IsDirectory,
    UnknownError
}

enum_gen! {
    /// Defines all errors that can occur in [`ProcessMonitor::state()`].
    ProcessMonitorStateError
  entry:
    CorruptedState,
    Interrupt,
    FailedToAcquireUniqueProcessIdFromContextFile,
    FailedToAcquireUniqueProcessId,
    InternalError,
    UnknownError(i32)

  mapping:
    ProcessMonitorOpenError,
    FileStatError
}

impl From<FileGetLockStateError> for ProcessMonitorStateError {
    fn from(value: FileGetLockStateError) -> Self {
        match value {
            FileGetLockStateError::InterruptedBySignal => ProcessMonitorStateError::Interrupt,
            FileGetLockStateError::UnknownError(_) => ProcessMonitorStateError::InternalError,
        }
    }
}

enum_gen! {
    /// Defines all errors that can occur when a new [`ProcessCleaner`] is created.
    ProcessCleanerCreateError
  entry:
    ProcessIsStillAlive,
    ProcessIsInitializedOrCrashedDuringInitialization,
    ProcessIsBeingCleanedUpOrCrashedDuringCleanup,
    OwnedByAnotherProcess,
    Interrupt,
    FailedToAcquireLockState,
    FailedToAcquireUniqueProcessId,
    UnableToOpenContextFile,
    UnableToOpenStateFile,
    UnableToOpenOwnerLockFile,
    InvalidCleanerPathName,
    DoesNotExist,
    UnknownError

  mapping:
    ProcessMonitorStateError
}

/// The builder of the [`ProcessGuard`]
/// ```
/// # extern crate iceoryx2_bb_loggers;
///
/// use iceoryx2_bb_posix::process_state::*;
///
/// let process_state_path = FilePath::new(b"process_state_file").unwrap();
///
/// // start monitoring from this point on
/// let guard = ProcessGuardBuilder::new().create(&process_state_path).expect("");
///
/// // normal application code
///
/// // stop monitoring
/// drop(guard);
/// ```
#[derive(Debug)]
pub struct ProcessGuardBuilder {
    directory_permissions: Permission,
    guard_permissions: Permission,
}

impl Default for ProcessGuardBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessGuardBuilder {
    /// Creates a new instance
    pub fn new() -> Self {
        Self {
            directory_permissions: Permission::OWNER_ALL
                | Permission::GROUP_READ_EXEC
                | Permission::OTHERS_READ_EXEC,
            guard_permissions: Permission::OWNER_READ | Permission::OWNER_WRITE,
        }
    }

    /// Defines the [`Directory`] [`Permission`]s of the [`Directory`] that
    /// will be created when the [`Directory`] from the provided [`FilePath`]
    /// does not exist.
    pub fn directory_permissions(mut self, value: Permission) -> Self {
        self.directory_permissions = value;
        self
    }

    /// Defines the [`Permission`]s of the [`ProcessGuard`].
    pub fn guard_permissions(mut self, value: Permission) -> Self {
        self.guard_permissions = value;
        self
    }

    fn create_context_permissions(&self) -> Permission {
        let mut permission = Permission::OWNER_READ;
        if self.guard_permissions.has(Permission::GROUP_READ) {
            permission |= Permission::GROUP_READ;
        }
        if self.guard_permissions.has(Permission::OTHERS_READ) {
            permission |= Permission::OTHERS_READ;
        }

        permission
    }

    /// Creates a new [`ProcessGuard`]. As soon as it is created successfully another process can
    /// monitor the state of the process. One cannot create multiple [`ProcessGuard`]s that use the
    /// same `path`. But one can create multiple [`ProcessGuard`]s that are using different
    /// `path`s.
    ///
    /// ```
    /// # extern crate iceoryx2_bb_loggers;
    ///
    /// use iceoryx2_bb_posix::process_state::*;
    ///
    /// let process_state_path = FilePath::new(b"process_state_file").unwrap();
    ///
    /// // start monitoring from this point on
    /// let guard = ProcessGuardBuilder::new().create(&process_state_path).expect("");
    /// ```
    pub fn create(self, path: &FilePath) -> Result<ProcessGuard, ProcessGuardCreateError> {
        let origin = "ProcessGuard::new()";
        let msg = format!("Unable to create new ProcessGuard with the file \"{path}\"");

        let mut lock_guard = fatal_panic!(from origin, when PROCESS_STATE_TRACKING.lock(),
            "This should never happen. {msg} since the global mutex could not be locked.");
        let tracker_guard = fail!(from origin, when TrackerGuard::new_alive(path, &mut lock_guard),
                "{} since the process guard already exists.", msg);
        tracker_guard.acquire_ownership();

        let context_path = generate_context_path(path)
            .map_err(|_| ProcessGuardCreateError::InvalidCleanerPathName)?;
        let owner_lock_path = generate_owner_lock_path(path)
            .map_err(|_| ProcessGuardCreateError::InvalidCleanerPathName)?;

        fail!(from origin, when Self::create_directory(path, self.directory_permissions),
            "{} since the directory \"{}\" of the process guard could not be created", msg, path);

        let mut context_file = fail!(from origin, when Self::create_file(&context_path, INIT_PERMISSION),
                                "{msg} since the context file \"{context_path}\" could not be created.");

        let mut state_file = fail!(from origin, when Self::create_file(path, INIT_PERMISSION),
                                "{} since the state file \"{}\" could not be created.", msg, path);

        let mut owner_lock_file = fail!(from origin, when Self::create_file(&owner_lock_path, INIT_PERMISSION),
                                    "{} since the owner_lock file \"{}\" could not be created.", msg, owner_lock_path);

        let unique_process_id = fail!(from origin,
                                      when Process::unique_id(),
                                      with ProcessGuardCreateError::FailedToAcquireUniqueProcessId,
                                      "{msg} since the unique process id could not be acquired.");

        fail!(from origin,
              when context_file.write_val(&unique_process_id.value()),
              with ProcessGuardCreateError::FailedToWriteUniqueProcessIdIntoContextFile,
              "{msg} since the unique process could not be written to the owner file.");

        match unsafe { state_file.try_lock(LockType::Write) } {
            Ok(Some(lock)) => {
                // SAFE: lock is bound to the lifetime of the state_file
                unsafe { lock.leak() };
            }
            Ok(None) => {
                fail!(from origin, with ProcessGuardCreateError::ContractViolation,
                        "{} since another process holds the lock of a process state that is in initialization.", msg);
            }
            Err(FileTryLockError::InterruptedBySignal) => {
                fail!(from origin, with ProcessGuardCreateError::Interrupt,
                        "{} since an interrupt signal was received while locking the file.", msg);
            }
            Err(FileTryLockError::FileRemovedFromFileSystem) => {
                fail!(from origin, with ProcessGuardCreateError::SystemCorrupted,
                    "{msg} since an external process removed the state file while it was being initialized.");
            }
            Err(v) => {
                fail!(from origin, with ProcessGuardCreateError::UnknownError(0),
                        "{} since an unknown failure occurred while locking the file ({:?}).", msg, v);
            }
        }

        if let Err(e) = owner_lock_file.set_permission(self.guard_permissions) {
            fail!(from origin, with ProcessGuardCreateError::UnknownError(0),
                "{msg} since the final permissions could not be applied to the owner file \"{owner_lock_path}\" due to an internal failure. [{e:?}]");
        }

        if let Err(e) = state_file.set_permission(self.guard_permissions) {
            fail!(from origin, with ProcessGuardCreateError::UnknownError(0),
                "{msg} since the final permissions could not be applied to the state file \"{path}\" due to an internal failure. [{e:?}]");
        }

        match context_file.set_permission(self.create_context_permissions()) {
            Ok(()) => {
                trace!(from "ProcessGuard::new()", "create process state \"{}\" for monitoring", path);
                tracker_guard.release_ownership();
                Ok(ProcessGuard {
                    files: StateFiles {
                        state: Some(state_file),
                        owner_lock: Some(owner_lock_file),
                        context: Some(context_file),
                    },
                })
            }
            Err(v) => {
                fail!(from origin, with ProcessGuardCreateError::UnknownError(0),
                    "{} since the final permissions could not be applied to the context file \"{context_path}\" due to an internal failure ({:?}).", msg, v);
            }
        }
    }

    fn create_directory(
        path: &FilePath,
        permissions: Permission,
    ) -> Result<(), ProcessGuardCreateError> {
        let origin = "ProcessGuard::create_directory()";
        let msg = format!(
            "Unable to create directory \"{}\" for new ProcessGuard state with the file \"{}\"",
            path.path(),
            path
        );

        let dir_path = path.path();

        if dir_path.is_empty() {
            return Ok(());
        }

        match Directory::does_exist(&dir_path) {
            Ok(true) => Ok(()),
            Ok(false) => match Directory::create(&dir_path, permissions) {
                Ok(_) | Err(DirectoryCreateError::DirectoryAlreadyExists) => Ok(()),
                Err(DirectoryCreateError::InsufficientPermissions) => {
                    fail!(from origin, with ProcessGuardCreateError::InsufficientPermissions,
                    "{} since the directory {} could not be created due to insufficient permissions.",
                    msg, dir_path);
                }
                Err(DirectoryCreateError::ReadOnlyFilesystem) => {
                    fail!(from origin, with ProcessGuardCreateError::ReadOnlyFilesystem,
                    "{} since the directory {} could not be created since it is located on an read-only file system.",
                    msg, dir_path);
                }
                Err(DirectoryCreateError::NoSpaceLeft) => {
                    fail!(from origin, with ProcessGuardCreateError::NoSpaceLeft,
                    "{} since the directory {} could not be created since there is no space left.",
                    msg, dir_path);
                }
                Err(v) => {
                    fail!(from origin, with ProcessGuardCreateError::NoSpaceLeft,
                    "{} since the directory {} could not be created due to an unknown failure ({:?}).",
                    msg, dir_path, v);
                }
            },
            Err(MetadataFromPathError::InsufficientPermissions) => {
                fail!(from origin, with ProcessGuardCreateError::InsufficientPermissions,
                    "{} since the directory {} could not be accessed due to insufficient permissions.",
                    msg, dir_path);
            }
            Err(MetadataFromPathError::PathPrefixIsNotADirectory) => {
                fail!(from origin, with ProcessGuardCreateError::InvalidDirectory,
                    "{} since the directory {} is actually not a valid directory.", msg, dir_path);
            }
            Err(v) => {
                fail!(from origin, with ProcessGuardCreateError::UnknownError(0),
                    "{} since an unknown failure occurred ({:?}) while checking if directory {} exists.",
                    msg, v, dir_path);
            }
        }
    }

    fn create_file(
        path: &FilePath,
        permission: Permission,
    ) -> Result<File, ProcessGuardCreateError> {
        let origin = "ProcessGuard::file()";
        let msg = format!("Unable to create new ProcessGuard state file \"{path}\"");

        match FileBuilder::new(path)
            .has_ownership(true)
            .creation_mode(CreationMode::CreateExclusive)
            .permission(permission)
            .create()
        {
            Ok(f) => Ok(f),
            Err(FileCreationError::InsufficientPermissions) => {
                fail!(from origin, with ProcessGuardCreateError::InsufficientPermissions,
                    "{} due to insufficient permissions.", msg);
            }
            Err(FileCreationError::FileAlreadyExists) => {
                fail!(from origin, with ProcessGuardCreateError::AlreadyExists,
                    "{} since the underlying file already exists.", msg);
            }
            Err(FileCreationError::IsDirectory) => {
                fail!(from origin, with ProcessGuardCreateError::IsDirectory,
                    "{} since the path is a directory.", msg);
            }
            Err(FileCreationError::NoSpaceLeft) => {
                fail!(from origin, with ProcessGuardCreateError::NoSpaceLeft,
                    "{} since there is no space left on the device.", msg);
            }
            Err(FileCreationError::FilesytemIsReadOnly) => {
                fail!(from origin, with ProcessGuardCreateError::ReadOnlyFilesystem,
                    "{} since the file system is read only.", msg);
            }
            Err(v) => {
                fail!(from origin, with ProcessGuardCreateError::UnknownError(0),
                    "{} due to an internal failure ({:?}).", msg, v);
            }
        }
    }
}

#[derive(Debug)]
struct StateFiles {
    state: Option<File>,
    owner_lock: Option<File>,
    context: Option<File>,
}

impl Abandonable for StateFiles {
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let msg = "Unable to abandon state files";
        let this = unsafe { this.as_mut() };
        let mut lock_guard = fatal_panic!(from "StateFiles::abandon_in_place",
            when PROCESS_STATE_TRACKING.lock(),
            "This should never happen. {msg} since the global mutex could not be locked.");

        if let Some(path) = this.state.as_ref().and_then(|f| f.path())
            && let Some(entry) = lock_guard.get_mut(path)
        {
            if !entry.owned_by_process {
                lock_guard.remove(path);
            } else {
                entry.state = ProcessState::Dead;
            }
        }

        for file in [&mut this.state, &mut this.owner_lock, &mut this.context] {
            if let Some(f) = file.take() {
                f.abandon();
            }
        }
    }
}

impl Drop for StateFiles {
    fn drop(&mut self) {
        let msg = "Unable to remove the ProcessGuard";
        let origin = format!("{:?}", self);
        let state_path = self.state.as_ref().and_then(|v| v.path()).cloned();
        let has_ownership = self
            .state
            .as_ref()
            .map(|v| v.has_ownership())
            .unwrap_or(false);
        let mut lock_guard = fatal_panic!(from origin, when PROCESS_STATE_TRACKING.lock(),
            "This should never happen. {msg} since the global mutex could not be locked.");
        let _tracker_guard = if has_ownership {
            state_path.as_ref().map(|p| {
                let t = TrackerGuard::new(p, &mut lock_guard);
                t.acquire_ownership();
                t
            })
        } else {
            None
        };

        // The drop order is important, the last entry must be the context file so that we can also recover if
        // the cleaner process dies in the middle of cleaning up the resources
        //
        // Therefore, we check explicitly if a file has the ownership and remove it explicitly instead of
        // handling this via RAII
        for file in [&mut self.state, &mut self.owner_lock, &mut self.context] {
            let Some(mut file) = file.take() else {
                continue;
            };

            if file.has_ownership() {
                let file_path = *file
                    .path()
                    .expect("created from path therefore it always contains a value");
                if let Err(e) = file.set_permission(Permission::OWNER_READ_WRITE) {
                    warn!(from origin,
                        "{msg} since the access rights of the file \"{:?}\" could not be elevated to grant permissions to remove the file. [{e:?}]",
                        file_path);
                }
                if let Err(e) = file.remove_self() {
                    warn!(from origin, "{msg} since the file \"{:?}\" could not be removed. [{e:?}]", file_path)
                }
            }
        }
    }
}

/// A guard for a process that makes the process monitorable by a [`ProcessMonitor`] as long as it
/// is in scope. When it goes out of scope the process is no longer monitorable.
///
/// ```
/// # extern crate iceoryx2_bb_loggers;
/// use iceoryx2_bb_posix::process_state::*;
///
/// let process_state_path = FilePath::new(b"process_state_file").unwrap();
///
/// // start monitoring from this point on
/// let guard = ProcessGuardBuilder::new()
///     .create(&process_state_path).expect("");
///
/// // normal application code
///
/// // stop monitoring
/// drop(guard);
/// ```
#[derive(Debug)]
pub struct ProcessGuard {
    files: StateFiles,
}

impl Abandonable for ProcessGuard {
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        let msg = "Unable to stage death";

        if let Err(e) = this
            .files
            .context
            .as_mut()
            .expect("contains always a value, only removed on destruction")
            .write_val_at(0, &UniqueProcessId::new_zeroed())
        {
            // The usage of `fatal_panic` is safe since the API shall be used only for testing.
            fatal_panic!(from this, "{msg} since the state file could not be overridden with zeros. [{e:?}]");
        }

        unsafe { StateFiles::abandon_in_place(NonNull::from_mut(&mut this.files)) };
    }
}

fn generate_owner_lock_path(path: &FilePath) -> Result<FilePath, SemanticStringError> {
    let mut owner_lock_path = *path;
    fail!(from "generate_owner_lock_path()",
          when owner_lock_path.push_bytes(OWNER_LOCK_SUFFIX),
          "Unable to construct a valid file path from \"{path}\" and the suffix and the owner lock suffix.");
    Ok(owner_lock_path)
}

fn generate_context_path(path: &FilePath) -> Result<FilePath, SemanticStringError> {
    let mut context_path = *path;
    fail!(from "generate_context_path()",
          when context_path.push_bytes(CONTEXT_SUFFIX),
          "Unable to construct a valid file path from \"{path}\" and the suffix and the context suffix.");
    Ok(context_path)
}

impl ProcessGuard {
    /// Removes by force an existing [`ProcessGuard`]. This is useful when stale resources of
    /// a dead process need to be cleaned up.
    ///
    /// # Safety
    ///
    ///  - Users must ensure that no [`Process`] currently has
    ///    an instance of [`ProcessGuard`], [`ProcessCleaner`] and [`ProcessMonitor`] that
    ///    will be removed.
    pub unsafe fn remove(file: &FilePath) -> Result<bool, FileRemoveError> {
        let msg = "Unable to remove process guard resources";
        let origin = "ProcessGuard::remove()";

        let mut lock_guard = fatal_panic!(from "ProcessGuard::abandon_in_place()",
            when PROCESS_STATE_TRACKING.lock(),
            "This should never happen. {msg} since the global mutex could not be locked.");
        lock_guard.remove(file);

        let owner_lock_path = generate_owner_lock_path(file)
            .map_err(|_| FileRemoveError::MaxSupportedPathLengthExceeded)?;

        let mut result = match File::remove(file) {
            Ok(v) => v,
            Err(e) => {
                fail!(from origin, with e,
                "{msg} since the underlying file \"{file}\" could not be removed.");
            }
        };

        result &= match File::remove(&owner_lock_path) {
            Ok(v) => v,
            Err(e) => {
                fail!(from origin, with e,
                "{msg} since the underlying owner lock file \"{owner_lock_path}\" could not be removed.");
            }
        };

        Ok(result)
    }

    /// Returns the [`FilePath`] under which the underlying file is stored.
    pub fn path(&self) -> &FilePath {
        self.files
            .state
            .as_ref()
            .expect("contains always a value, only removed on destruction")
            .path()
            .expect("file is created from path and contains always a path")
    }
}

/// Monitor processes that have created a [`ProcessGuard`]. If the process dies, shutdowns or is
/// alive the monitor will detect it.
///
/// # Example
///
/// ```
/// # extern crate iceoryx2_bb_loggers;
///
/// use iceoryx2_bb_posix::process_state::*;
///
/// let process_state_path = FilePath::new(b"process_state_file").unwrap();
///
/// let mut monitor = ProcessMonitor::new(&process_state_path).unwrap();
///
/// match monitor.state().expect("") {
///     // Process is alive and well
///     ProcessState::Alive => (),
///
///     // The process state file is created, this should state should persist only a very small
///     // fraction of time
///     ProcessState::Starting => (),
///
///     // Process died, we have to inform other interested parties and maybe cleanup some
///     // resources
///     ProcessState::Dead => {
///         // monitored process crashed, perform cleanup
///
///         match ProcessCleaner::new(&process_state_path) {
///             Ok(guard) => {
///                 // we own the old resources of the abnormally terminated process
///                 // this is the place where we remove them
///             }
///             Err(ProcessCleanerCreateError::OwnedByAnotherProcess) => {
///                 // Some other process is cleaning up all resources
///             }
///             Err(e) => {
///                 // custom error handling
///             },
///         };
///     },
///
///     // Process dies and another process is performing the cleanup currently
///     ProcessState::CleaningUp => (),
///
///     // The monitored process does not exist, maybe it did not yet start or already performed
///     // a clean shutdown.
///     ProcessState::DoesNotExist => (),
/// }
/// ```
#[derive(Debug)]
pub struct ProcessMonitor {
    state_path: FilePath,
    owner_lock_path: FilePath,
    context_path: FilePath,
}

impl ProcessMonitor {
    /// Creates a new [`ProcessMonitor`] that can obtain the state of the process that will be
    /// monitored.
    ///
    /// # Example
    ///
    /// ```
    /// # extern crate iceoryx2_bb_loggers;
    ///
    /// use iceoryx2_bb_posix::process_state::*;
    ///
    /// let process_state_path = FilePath::new(b"process_state_file").unwrap();
    ///
    /// let mut monitor = ProcessMonitor::new(&process_state_path).expect("");
    /// ```
    pub fn new(path: &FilePath) -> Result<Self, ProcessMonitorCreateError> {
        let owner_lock_path = generate_owner_lock_path(path)
            .map_err(|_| ProcessMonitorCreateError::InvalidCleanerPathName)?;
        let context_path = generate_context_path(path)
            .map_err(|_| ProcessMonitorCreateError::InvalidCleanerPathName)?;

        let new_self = Self {
            state_path: *path,
            owner_lock_path,
            context_path,
        };

        Ok(new_self)
    }

    /// Returns the path of the underlying file of the [`ProcessGuard`].
    pub fn path(&self) -> &FilePath {
        &self.state_path
    }

    /// Returns the current state of the process that is monitored.
    ///
    /// # Example
    ///
    /// ```
    /// # extern crate iceoryx2_bb_loggers;
    ///
    /// use iceoryx2_bb_posix::process_state::*;
    ///
    /// let process_state_path = FilePath::new(b"process_state_file").unwrap();
    ///
    /// let mut monitor = ProcessMonitor::new(&process_state_path).expect("");
    ///
    /// match monitor.state().expect("") {
    ///     // Process is alive and well
    ///     ProcessState::Alive => (),
    ///
    ///     // The process state file is created, this should state should persist only a very small
    ///     // fraction of time
    ///     ProcessState::Starting => (),
    ///
    ///     // Process died, we have to inform other interested parties and maybe cleanup some
    ///     // resources
    ///     ProcessState::Dead => (),
    ///
    ///     // The monitored process does not exist, maybe it did not yet start or already performed
    ///     // a clean shutdown.
    ///     ProcessState::DoesNotExist => (),
    ///
    ///     // The monitored process crashed and another process acquired the [`ProcessCleaner`]
    ///     // to remove its remaining resources
    ///     ProcessState::CleaningUp => (),
    /// }
    /// ```
    pub fn state(&self) -> Result<ProcessState, ProcessMonitorStateError> {
        let msg = "Unable to acquire ProcessState";
        let lock_guard = fatal_panic!(from self, when PROCESS_STATE_TRACKING.lock(),
            "This should never happen. {msg} since the global mutex could not be locked.");

        if let Some(v) = lock_guard.get(&self.state_path) {
            return Ok(v.state);
        }

        let my_process_id = match Process::unique_id() {
            Ok(v) => v,
            Err(e) => {
                fail!(from self, with ProcessMonitorStateError::FailedToAcquireUniqueProcessId,
                    "{msg} since the unique process id could not be acquired. [{e:?}]");
            }
        };

        // first we need to acquire the metadata of the context path and check if has
        // `INIT_PERMISSION` since it could be in init mode. After the initialization we can open it with
        // AccessMode::Read
        match Metadata::from_path(&self.context_path.into()) {
            Ok(metadata) => {
                if metadata.permission() == INIT_PERMISSION {
                    return Ok(ProcessState::Starting);
                }
            }
            Err(MetadataFromPathError::DoesNotExist) => {
                return Ok(ProcessState::DoesNotExist);
            }
            Err(e) => {
                fail!(from self, with ProcessMonitorStateError::InternalError,
                    "{msg} since the context file \"{}\" metadata could not be acquired. [{e:?}]", self.context_path);
            }
        };

        if let Some(context_file) = Self::open_file(self, &self.context_path, AccessMode::Read)? {
            let other_process_id: UniqueProcessId = match context_file.read_val() {
                Ok(v) => v,
                Err(e) => {
                    fail!(from self, with ProcessMonitorStateError::FailedToAcquireUniqueProcessIdFromContextFile,
                              "{msg} since the unique process id contained in the owner lock file could not be read. [{e:?}]");
                }
            };

            if my_process_id == other_process_id {
                return Ok(ProcessState::Alive);
            }

            other_process_id
        } else {
            return Ok(ProcessState::DoesNotExist);
        };

        if let Some(owner_lock_file) =
            Self::open_file(self, &self.owner_lock_path, AccessMode::Write)?
        {
            let lock_state = fail!(from self,
                                    when has_write_lock(&owner_lock_file),
                                    "{} since the lock state of the owner_lock file could not be acquired.", msg);
            if lock_state {
                return Ok(ProcessState::CleaningUp);
            }
        } else {
            match File::does_exist(&self.state_path) {
                Ok(true) => {
                    fail!(from self, with ProcessMonitorStateError::CorruptedState,
                        "{msg} since the process state is corruped.");
                }
                Ok(false) => (),
                Err(e) => {
                    fail!(from self, with ProcessMonitorStateError::InternalError,
                        "{msg} since it is not possible to check if the state file \"{}\" does exist. [{e:?}]",
                        self.state_path);
                }
            }

            return Ok(ProcessState::CleaningUp);
        }

        // IMPORTANT: it is essential that the state file is only then opened when it is ensured that the
        // ProcessGuard is not hold by the same process. Otherwise, the lock is released as soon as the
        // state file is closed. This is a weird case in some OSes that release a file lock as soon as
        // any file descriptor is closed to that file, even when other file descriptors to that same file
        // are still open.
        match Self::open_file(self, &self.state_path, AccessMode::Write)? {
            Some(state_file) => {
                let lock_state = fail!(from self, when has_write_lock(&state_file),
                                    "{} since the lock state of the state file could not be acquired.", msg);
                Ok(if lock_state {
                    ProcessState::Alive
                } else {
                    ProcessState::Dead
                })
            }
            None => Ok(ProcessState::CleaningUp),
        }
    }

    fn open_file<T: Debug + ?Sized>(
        origin: &T,
        path: &FilePath,
        access_mode: AccessMode,
    ) -> Result<Option<File>, ProcessMonitorOpenError> {
        let msg = format!(
            "Unable to open ProcessMonitor state file \"{path}\" with access mode {:?}",
            access_mode
        );

        match FileBuilder::new(path).open_existing(access_mode) {
            Ok(f) => Ok(Some(f)),
            Err(FileOpenError::FileDoesNotExist) => Ok(None),
            Err(FileOpenError::IsDirectory) => {
                fail!(from origin, with ProcessMonitorOpenError::IsDirectory,
                    "{} since the path is a directory.", msg);
            }
            Err(FileOpenError::InsufficientPermissions) => {
                fail!(from origin, with ProcessMonitorOpenError::InsufficientPermissions,
                    "{} due to insufficient permissions.", msg);
            }
            Err(FileOpenError::Interrupt) => {
                fail!(from origin, with ProcessMonitorOpenError::Interrupt,
                    "{} since an interrupt signal was received.", msg);
            }
            Err(v) => {
                fail!(from origin, with ProcessMonitorOpenError::UnknownError,
                    "{} since an unknown failure occurred ({:?}).", msg, v);
            }
        }
    }
}

/// A guard for the remains of an abnormal terminated process. The instance that owns the
/// [`ProcessCleaner`] is allowed to cleanup all resources - no one else is. When it goes out of
/// scope it will remove all state files that were created with [`ProcessGuard`].
/// When the process that owns the [`ProcessCleaner`] terminates abnormally as well, the
/// [`ProcessCleaner`] guard can be acquired by another process again.
///
/// ```no_run
/// # extern crate iceoryx2_bb_loggers;
///
/// use iceoryx2_bb_posix::process_state::*;
///
/// let process_state_path = FilePath::new(b"process_state_file").unwrap();
///
/// match ProcessCleaner::new(&process_state_path) {
///     Ok(guard) => {/* cleanup all process resources */},
///     Err(_) => (),
/// }
/// ```
#[derive(Debug)]
pub struct ProcessCleaner {
    files: StateFiles,
}

impl Abandonable for ProcessCleaner {
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };

        unsafe { StateFiles::abandon_in_place(NonNull::from_mut(&mut this.files)) };
    }
}

impl ProcessCleaner {
    /// Creates a new [`ProcessCleaner`]. Succeeds when the process that creates the state files
    /// with the [`ProcessGuard`] died an no other process has acquired the resources for cleanup
    /// with [`ProcessCleaner::new()`].
    pub fn new(path: &FilePath) -> Result<Self, ProcessCleanerCreateError> {
        let msg = format!("Unable to instantiate ProcessCleaner \"{path}\"");
        let origin = "ProcessCleaner::new()";

        let monitor = ProcessMonitor::new(path)
            .map_err(|_| ProcessCleanerCreateError::InvalidCleanerPathName)?;
        match monitor.state() {
            Ok(ProcessState::Dead) => Self::acquire_for_dead_process(&monitor),
            Ok(ProcessState::Alive) => {
                fail!(from origin, with ProcessCleanerCreateError::ProcessIsStillAlive,
                    "{} since the corresponding process is still alive.", msg);
            }
            Ok(ProcessState::DoesNotExist) => {
                fail!(from origin, with ProcessCleanerCreateError::DoesNotExist,
                    "{} since the process state file does not exist.", msg);
            }
            Ok(ProcessState::CleaningUp) => {
                fail!(from origin, with ProcessCleanerCreateError::ProcessIsBeingCleanedUpOrCrashedDuringCleanup,
                    "{} since another process already has instantiated a ProcessCleaner.", msg);
            }
            Ok(ProcessState::Starting) => {
                fail!(from origin, with ProcessCleanerCreateError::ProcessIsInitializedOrCrashedDuringInitialization,
                    "{} since it seems that the ProcessGuard is still being created or it has crashed during initialization.", msg);
            }
            Err(e) => {
                fail!(from origin, with e.into(),
                    "{} since the process state could not be acquired. [{e:?}]", msg);
            }
        }
    }

    // A previous Dead observation alone never authorizes taking ownership.
    fn acquire_for_dead_process(
        monitor: &ProcessMonitor,
    ) -> Result<Self, ProcessCleanerCreateError> {
        let path = monitor.path();
        let context_path = &monitor.context_path;
        let owner_lock_path = &monitor.owner_lock_path;
        let msg = format!("Unable to instantiate ProcessCleaner \"{path}\"");
        let origin = "ProcessCleaner::new()";

        let context_file = match ProcessMonitor::open_file(origin, context_path, AccessMode::Read) {
            Ok(Some(file)) => file,
            Ok(None) => {
                fail!(from origin, with ProcessCleanerCreateError::DoesNotExist,
                    "{} since the process context file does not exist.", msg);
            }
            Err(e) => {
                fail!(from origin, with ProcessCleanerCreateError::UnableToOpenContextFile,
                    "{} since the context file \"{context_path}\" could not be opened. [{e:?}]", msg);
            }
        };

        let mut lock_guard = fatal_panic!(from origin, when PROCESS_STATE_TRACKING.lock(),
            "This should never happen. {msg} since the global mutex could not be locked.");

        match TrackerGuard::new_cleaning_up(path, &mut lock_guard) {
            Ok(v) => v.release_ownership(),
            Err(e) => {
                fail!(from origin, with e,
                    "{msg} since the internal tracking failed. [{e:?}]");
            }
        };

        let owner_lock_file = match ProcessMonitor::open_file(
            origin,
            owner_lock_path,
            AccessMode::Write,
        ) {
            Ok(Some(file)) => file,
            Ok(None) => {
                fail!(from origin, with ProcessCleanerCreateError::ProcessIsBeingCleanedUpOrCrashedDuringCleanup,
                    "{} since the process state is either being cleaned up or crashed during cleanup.", msg);
            }
            Err(e) => {
                fail!(from origin, with ProcessCleanerCreateError::UnableToOpenOwnerLockFile,
                    "{} since the owner lock file \"{owner_lock_path}\" could not be opened. [{e:?}]", msg);
            }
        };

        let state_file = match ProcessMonitor::open_file(origin, path, AccessMode::Write) {
            Ok(Some(file)) => file,
            Ok(None) => {
                fail!(from origin, with ProcessCleanerCreateError::ProcessIsBeingCleanedUpOrCrashedDuringCleanup,
                    "{} since the process state is either being cleaned up or crashed during cleanup.", msg);
            }
            Err(e) => {
                fail!(from origin, with ProcessCleanerCreateError::UnableToOpenStateFile,
                    "{} since the state file \"{path}\" could not be opened. [{e:?}]", msg);
            }
        };

        // Windows may allow a privileged reader to open a write-only context during
        // startup. Check the open object, not the path observed by the monitor.
        #[cfg(target_os = "windows")]
        {
            let metadata = fail!(from origin, when context_file.metadata(),
                with ProcessCleanerCreateError::UnableToOpenContextFile,
                "{msg} since the context file metadata could not be read.");
            if metadata.number_of_links() == 0 {
                fail!(from origin, with ProcessCleanerCreateError::DoesNotExist,
                    "{msg} since the context file was removed.");
            }
            if !metadata.permission().has(Permission::OWNER_READ) {
                fail!(from origin, with ProcessCleanerCreateError::ProcessIsInitializedOrCrashedDuringInitialization,
                    "{msg} since the context file is not ready.");
            }
        }

        let lock_state = fail!(from origin, when has_write_lock(&state_file),
            with ProcessCleanerCreateError::FailedToAcquireLockState,
            "{} since the lock state could not be acquired.", msg);

        if lock_state {
            fail!(from origin, with ProcessCleanerCreateError::ProcessIsStillAlive,
                "{} since the corresponding process is still alive.", msg);
        }

        let cleaner = Self::claim_files(context_file, owner_lock_file, state_file, &msg)?;
        lock_guard
            .entry(*path)
            .and_modify(|v| v.state = ProcessState::CleaningUp);
        Ok(cleaner)
    }

    fn claim_files(
        context_file: File,
        owner_lock_file: File,
        state_file: File,
        msg: &str,
    ) -> Result<Self, ProcessCleanerCreateError> {
        let origin = "ProcessCleaner::new()";
        match unsafe { owner_lock_file.try_lock(LockType::Write) } {
            Ok(Some(lock_guard)) => {
                // A competing cleaner may have unlinked the files and a new guard
                // reused their paths. Locking an unlinked file can still succeed.
                for (file, error) in [
                    (
                        &owner_lock_file,
                        ProcessCleanerCreateError::UnableToOpenOwnerLockFile,
                    ),
                    (
                        &state_file,
                        ProcessCleanerCreateError::UnableToOpenStateFile,
                    ),
                    (
                        &context_file,
                        ProcessCleanerCreateError::UnableToOpenContextFile,
                    ),
                ] {
                    let metadata = fail!(from origin, when file.metadata(), with error,
                        "{msg} since the file metadata could not be read.");
                    if metadata.number_of_links() == 0 {
                        fail!(from origin, with ProcessCleanerCreateError::DoesNotExist,
                            "{msg} since the file was removed while acquiring the owner lock.");
                    }
                }
                // DeleteFile can leave a Windows file pending deletion until its
                // last handle closes. Its link count alone cannot establish readiness.
                #[cfg(target_os = "windows")]
                {
                    let path = context_file.path().expect("opened by path");
                    match ProcessMonitor::open_file(origin, path, AccessMode::Read) {
                        Ok(Some(_)) => (),
                        Ok(None) => return Err(ProcessCleanerCreateError::DoesNotExist),
                        Err(_) => return Err(ProcessCleanerCreateError::UnableToOpenContextFile),
                    }
                }
                // SAFE: lock is bound to the lifetime of the owner_lock_file
                unsafe { lock_guard.leak() };
            }
            Ok(None) => {
                fail!(from origin, with ProcessCleanerCreateError::OwnedByAnotherProcess,
                    "{} since another process already has instantiated a ProcessCleaner.", msg);
            }
            Err(FileTryLockError::InterruptedBySignal) => {
                fail!(from origin, with ProcessCleanerCreateError::Interrupt,
                    "{} since an interrupt signal was received.", msg);
            }
            Err(FileTryLockError::FileRemovedFromFileSystem) => {
                fail!(from origin, with ProcessCleanerCreateError::DoesNotExist,
                    "{} since the process state file was cleaned up right before acquiring the lock.", msg);
            }
            Err(e) => {
                fail!(from origin, with ProcessCleanerCreateError::UnknownError,
                    "{} due to an unknown failure ({:?}).", msg, e);
            }
        }

        context_file.acquire_ownership();
        state_file.acquire_ownership();
        owner_lock_file.acquire_ownership();
        Ok(Self {
            files: StateFiles {
                state: Some(state_file),
                owner_lock: Some(owner_lock_file),
                context: Some(context_file),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::generate_file_path;

    #[test]
    fn stale_dead_observations_do_not_authorize_cleanup() {
        const CHILD_PATH: &str = "IOX2_TEST_LIVE_GUARD_PATH";
        if let Ok(path) = std::env::var(CHILD_PATH) {
            let path = FilePath::new(path.as_bytes()).unwrap();
            let monitor = ProcessMonitor::new(&path).unwrap();
            // Bypass both earlier decisions, as if the list and the cleaner
            // had each observed Dead. Only the final lock check can save us.
            assert_eq!(
                ProcessCleaner::acquire_for_dead_process(&monitor).err(),
                Some(ProcessCleanerCreateError::ProcessIsStillAlive)
            );
            assert_eq!(monitor.state().unwrap(), ProcessState::Alive);
            println!("live guard preserved");
            return;
        }

        let path = generate_file_path();
        let monitor = ProcessMonitor::new(&path).unwrap();
        // Keep the lock in a different process so the observer cannot use
        // PROCESS_STATE_TRACKING. Reuse the path after a real cleanup.
        for _ in 0..2 {
            let guard = ProcessGuardBuilder::new().create(&path).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "process_state::tests::stale_dead_observations_do_not_authorize_cleanup",
                    "--nocapture",
                ])
                .env(CHILD_PATH, path.as_str())
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("live guard preserved"));
            assert!(File::does_exist(&path).unwrap());
            guard.abandon();
            assert_eq!(monitor.state().unwrap(), ProcessState::Dead);
            drop(ProcessCleaner::new(&path).unwrap());
            assert_eq!(monitor.state().unwrap(), ProcessState::DoesNotExist);
        }
    }

    #[test]
    fn stale_owner_lock_cannot_claim_a_reused_path() {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};

        const TIMEOUT: core::time::Duration = core::time::Duration::from_secs(15);
        const CHILD_PATH: &str = "IOX2_TEST_REUSED_GUARD_PATH";
        const ROLE: &str = "IOX2_TEST_REUSE_ROLE";
        if let Ok(path) = std::env::var(CHILD_PATH) {
            let path = FilePath::new(path.as_bytes()).unwrap();
            match std::env::var(ROLE).unwrap().as_str() {
                "abandon" => ProcessGuardBuilder::new().create(&path).unwrap().abandon(),
                "clean" => drop(ProcessCleaner::new(&path).unwrap()),
                "replace" => {
                    let _guard = ProcessGuardBuilder::new().create(&path).unwrap();
                    println!("replacement ready");
                    std::io::stdout().flush().unwrap();
                    let (done, wait) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = done.send(std::io::stdin().read_line(&mut String::new()));
                    });
                    assert_eq!(wait.recv_timeout(TIMEOUT).unwrap().unwrap(), 0);
                }
                _ => unreachable!(),
            }
            return;
        }

        let path = generate_file_path();
        let monitor = ProcessMonitor::new(&path).unwrap();
        let child = |role: &str| {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args([
                    "--exact",
                    "process_state::tests::stale_owner_lock_cannot_claim_a_reused_path",
                    "--nocapture",
                ])
                .env(CHILD_PATH, path.as_str())
                .env(ROLE, role);
            command
        };

        assert!(child("abandon").status().unwrap().success());
        assert_eq!(monitor.state().unwrap(), ProcessState::Dead);
        let open = |path, mode| {
            ProcessMonitor::open_file("test", path, mode)
                .unwrap()
                .unwrap()
        };
        let context = open(&monitor.context_path, AccessMode::Read);
        let owner = open(&monitor.owner_lock_path, AccessMode::Write);
        let state = open(&path, AccessMode::Write);
        assert!(!has_write_lock(&state).unwrap());

        // A second cleaner finishes while we hold all three old descriptors.
        assert!(child("clean").status().unwrap().success());
        let replace = || {
            let mut replacement = child("replace")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let output = BufReader::new(replacement.stdout.take().unwrap());
            let (ready, wait) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                // Keep draining stdout until the test harness has printed its result.
                for line in output.lines().map_while(Result::ok) {
                    if line.contains("replacement ready") {
                        let _ = ready.send(());
                    }
                }
            });
            if wait.recv_timeout(TIMEOUT).is_err() {
                let _ = replacement.kill();
                let _ = replacement.wait();
                panic!("replacement did not acquire its guard");
            }
            assert_eq!(monitor.state().unwrap(), ProcessState::Alive);
            replacement
        };
        let claim = || ProcessCleaner::claim_files(context, owner, state, "stale cleaner").err();

        // A pending Windows deletion blocks reuse until the old handles close.
        let pending = cfg!(target_os = "windows")
            && !matches!(
                ProcessMonitor::open_file("test", &monitor.context_path, AccessMode::Read),
                Ok(Some(_))
            );
        let mut replacement;
        if pending {
            println!("context unavailable with old handles open");
            assert!(matches!(
                claim(),
                Some(
                    ProcessCleanerCreateError::DoesNotExist
                        | ProcessCleanerCreateError::UnableToOpenContextFile
                )
            ));
            replacement = replace();
        } else {
            replacement = replace();
            println!("path reused with old handles open");
            assert_eq!(claim(), Some(ProcessCleanerCreateError::DoesNotExist));
        }
        let exists = [path, monitor.owner_lock_path, monitor.context_path]
            .map(|file| File::does_exist(&file).unwrap());
        let observed = monitor.state().unwrap();
        drop(replacement.stdin.take());
        assert!(replacement.wait().unwrap().success());
        assert_eq!(exists, [true; 3]);
        assert_eq!(observed, ProcessState::Alive);
        assert_eq!(monitor.state().unwrap(), ProcessState::DoesNotExist);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn cleaner_rechecks_a_starting_context_even_after_a_dead_observation() {
        let path = generate_file_path();
        let monitor = ProcessMonitor::new(&path).unwrap();
        let _context =
            ProcessGuardBuilder::create_file(&monitor.context_path, INIT_PERMISSION).unwrap();
        let _state = ProcessGuardBuilder::create_file(&path, INIT_PERMISSION).unwrap();
        let _owner =
            ProcessGuardBuilder::create_file(&monitor.owner_lock_path, INIT_PERMISSION).unwrap();

        // An ordinary account can be denied read access. An administrator can
        // open the same file, but must still respect the initialization marker.
        assert!(matches!(
            ProcessCleaner::acquire_for_dead_process(&monitor),
            Err(
                ProcessCleanerCreateError::ProcessIsInitializedOrCrashedDuringInitialization
                    | ProcessCleanerCreateError::UnableToOpenContextFile
            )
        ));
        assert_eq!(monitor.state().unwrap(), ProcessState::Starting);
    }
}
