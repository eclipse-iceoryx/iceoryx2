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

//! File based implementation of [`StaticStorage`].
//!
//! `create` initializes a private file and publishes it atomically without
//! replacing an existing storage. Explicit `create_locked` reservations remain
//! visible before initialization and retain their reservation semantics.
//!
//! # Example
//!
//! ```
//! # extern crate iceoryx2_bb_loggers;
//!
//! use iceoryx2_bb_system_types::file_name::FileName;
//! use iceoryx2_bb_system_types::path::Path;
//! use iceoryx2_bb_container::semantic_string::SemanticString;
//! use iceoryx2_cal::static_storage::file::*;
//!
//! let mut content = "some storage content".to_string();
//! let custom_config = Configuration::default()
//!                         .suffix(&FileName::new(b".conifg").unwrap())
//!                         .path_hint(&Path::new(b"/tmp").unwrap());
//!
//! let storage_name = FileName::new(b"myStaticStorage").unwrap();
//! let owner = Builder::new(&storage_name)
//!                 .config(&custom_config)
//!                 .create(content.as_bytes()).unwrap();
//!
//! // usually a different process
//! let initialization_timeout = core::time::Duration::from_millis(100);
//! let reader = Builder::new(&storage_name)
//!                 // if the config here differs the wrong static storage may be opened
//!                 .config(&custom_config)
//!                 .open(initialization_timeout).unwrap();
//!
//! let content_length = reader.len();
//! let mut content = String::from_utf8(vec![b' '; content_length as usize]).unwrap();
//! reader.read(unsafe { content.as_mut_vec() }.as_mut_slice()).unwrap();
//!
//! println!("Storage {} content: {}", reader.name(), content);
//! ```

use iceoryx2_bb_concurrency::atomic::Ordering;

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use core::ptr::NonNull;
use iceoryx2_bb_posix::metadata::MetadataFromPathError;

pub use crate::named_concept::*;
pub use crate::static_storage::*;

use iceoryx2_bb_concurrency::atomic::AtomicBool;
use iceoryx2_bb_posix::adaptive_wait::{AdaptiveWaitBuilder, AdaptiveWaitStrategy};
use iceoryx2_bb_posix::{
    directory::*, file::*, file_descriptor::FileDescriptorManagement, file_type::FileType,
};
use iceoryx2_log::{fail, trace, warn};

const INIT_PERMISSIONS: Permission = Permission::OWNER_READ_WRITE;

#[cfg(not(feature = "dev_permissions"))]
const FINAL_PERMISSIONS: Permission = Permission::OWNER_READ;

#[cfg(not(feature = "dev_permissions"))]
const DIR_PERMISSIONS: Permission = Permission::OWNER_ALL.const_bitor(Permission::GROUP_READ_EXEC);

#[cfg(feature = "dev_permissions")]
const FINAL_PERMISSIONS: Permission = Permission::OWNER_READ
    .const_bitor(Permission::GROUP_READ)
    .const_bitor(Permission::OTHERS_READ);
#[cfg(feature = "dev_permissions")]
const DIR_PERMISSIONS: Permission = Permission::ALL;

/// The custom configuration of the [`Storage`].
#[derive(Clone, Debug)]
pub struct Configuration {
    path: Path,
    suffix: FileName,
    prefix: FileName,
}

impl Default for Configuration {
    fn default() -> Self {
        Configuration {
            path: Storage::default_path_hint(),
            suffix: Storage::default_suffix(),
            prefix: Storage::default_prefix(),
        }
    }
}

impl crate::named_concept::NamedConceptConfiguration for Configuration {
    fn prefix(mut self, value: &FileName) -> Self {
        self.prefix = *value;
        self
    }

    fn get_prefix(&self) -> &FileName {
        &self.prefix
    }

    fn suffix(mut self, value: &FileName) -> Self {
        self.suffix = *value;
        self
    }

    fn path_hint(mut self, value: &Path) -> Self {
        self.path = *value;
        self
    }

    fn get_suffix(&self) -> &FileName {
        &self.suffix
    }

    fn get_path_hint(&self) -> &Path {
        &self.path
    }
}

impl crate::static_storage::StaticStorageConfiguration for Configuration {}

#[derive(Debug)]
pub struct Locked {
    static_storage: Storage,
    file: File,
}

impl Abandonable for Locked {
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        unsafe { Storage::abandon_in_place(NonNull::from_mut(&mut this.static_storage)) };
        unsafe { File::abandon_in_place(NonNull::from_mut(&mut this.file)) };
    }
}

impl NamedConcept for Locked {
    fn name(&self) -> &FileName {
        self.static_storage.name()
    }
}

impl StaticStorageLocked<Storage> for Locked {
    fn unlock(mut self, contents: &[u8]) -> Result<Storage, StaticStorageUnlockError> {
        let msg = "Failed to unlock storage";

        let bytes_written = match self.file.write(contents) {
            Ok(bytes_written) => bytes_written,
            Err(FileWriteError::InsufficientPermissions) => {
                fail!(from self, with StaticStorageUnlockError::InsufficientPermissions,
                    "{} due to insufficient permissions.", msg);
            }
            Err(FileWriteError::Interrupt) => {
                fail!(from self, with StaticStorageUnlockError::Interrupt,
                    "{} since an interrupt signal was raised.", msg);
            }
            Err(FileWriteError::NoSpaceLeft) => {
                fail!(from self, with StaticStorageUnlockError::NoSpaceLeft,
                    "{} since there is not enough space left to write the contents.", msg);
            }
            Err(e) => {
                fail!(from self, with StaticStorageUnlockError::InternalError,
                    "{} due to an unknown failure while writing the contents. [{e:?}]", msg);
            }
        };

        if bytes_written != contents.len() as u64 {
            fail!(from self, with StaticStorageUnlockError::NoSpaceLeft,
                "{} since the contents length is {} bytes but only {} bytes could be written to the file.",
                msg, contents.len(), bytes_written);
        }

        match self.file.sync_all() {
            Ok(()) => (),
            Err(FileSyncError::Interrupt) => {
                fail!(from self, with StaticStorageUnlockError::Interrupt,
                    "{} since an interrupt signal was raised while syncing the underlying file.", msg);
            }
            Err(e) => {
                fail!(from self, with StaticStorageUnlockError::InternalError,
                    "{} due to an unknown failure while syncing the underlying file. [{e:?}]", msg);
            }
        }

        match self.file.set_permission(FINAL_PERMISSIONS) {
            Ok(_) => (),
            Err(FileSetPermissionError::InsufficientPermissions) => {
                fail!(from self, with StaticStorageUnlockError::InsufficientPermissions,
                    "{} since the static storage could not be unlocked due to insufficient permissions.",
                    msg);
            }
            Err(e) => {
                fail!(from self, with StaticStorageUnlockError::InternalError,
                    "{} since the static storage could not be unlocked due to an unknown failure. [{e:?}]",
                    msg);
            }
        }

        self.static_storage.view.content = contents.to_vec();

        Ok(self.static_storage)
    }
}

/// Implements [`StaticStorage`] for a file.
#[derive(Debug)]
pub struct Storage {
    name: FileName,
    config: Configuration,
    has_ownership: AtomicBool,
    view: StorageView,
}

impl Abandonable for Storage {
    unsafe fn abandon_in_place(mut this: NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        unsafe { StorageView::abandon_in_place(NonNull::from_mut(&mut this.view)) };
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        if self.has_ownership.load(Ordering::Relaxed) {
            match unsafe { Self::remove_cfg(&self.name, &self.config) } {
                Ok(true) => (),
                Ok(false) => {
                    warn!(from self, "The static storage was already removed. This could be caused by a corrupted system.");
                }
                Err(v) => {
                    warn!(from self, "Unable to remove owned static storage due to {:?}. This may cause a leak and subsequent failures.", v);
                }
            }
        }
    }
}

impl crate::named_concept::NamedConcept for Storage {
    fn name(&self) -> &FileName {
        &self.name
    }
}

impl crate::named_concept::NamedConceptMgmt for Storage {
    type Configuration = Configuration;

    unsafe fn remove_cfg(
        storage_name: &FileName,
        config: &Self::Configuration,
    ) -> Result<bool, NamedConceptRemoveError> {
        let msg = format!("Unable to release static storage \"{storage_name}\"");
        let origin = "static_storage::file::Storage::remove_cfg()";

        let file_path = config.path_for(storage_name);

        match File::remove(&file_path) {
            Ok(v) => Ok(v),
            Err(FileRemoveError::InsufficientPermissions)
            | Err(FileRemoveError::PartOfReadOnlyFileSystem) => {
                fail!(from origin, with NamedConceptRemoveError::InsufficientPermissions,
                                "{} due to insufficient permissions.", msg);
            }
            Err(e) => {
                fail!(from origin, with NamedConceptRemoveError::InternalError,
                                "{} due to unknown failure ({:?}).", msg, e);
            }
        }
    }

    fn list_cfg(config: &Configuration) -> Result<Vec<FileName>, NamedConceptListError> {
        let msg = "Unable to list all storages";
        let origin = "static_storage::File::list_cfg()";

        match Directory::does_exist(&config.path) {
            Ok(true) => (),
            Ok(false) => return Ok(vec![]),
            Err(MetadataFromPathError::InsufficientPermissions) => {
                fail!(from origin, with NamedConceptListError::InsufficientPermissions,
                    "{} due to insufficient permissions to read the storage directory.", msg);
            }
            Err(e) => {
                fail!(from origin, with NamedConceptListError::InternalError,
                    "{} due to an internal failure while checking the existance of the storage directory \"{}\". [{e:?}]", 
                    msg, config.path);
            }
        }

        let directory = match Directory::new(&config.path) {
            Ok(directory) => directory,
            Err(DirectoryOpenError::InsufficientPermissions) => {
                fail!(from origin, with NamedConceptListError::InsufficientPermissions,
                    "{} due to insufficient permissions to read the storage directory.", msg);
            }
            Err(DirectoryOpenError::DoesNotExist) => {
                return Ok(vec![]);
            }
            Err(v) => {
                fail!(from origin, with NamedConceptListError::InternalError,
                    "{} due to failure ({:?}) while reading the storage directory (\"{}\").", msg, v, config.path);
            }
        };

        let entries = match directory.contents() {
            Ok(entries) => entries,
            Err(DirectoryReadError::InsufficientPermissions) => {
                fail!(from origin, with NamedConceptListError::InsufficientPermissions,
                    "{} due to insufficient permissions to acquire the directory contents.", msg);
            }
            Err(e) => {
                fail!(from origin, with NamedConceptListError::InternalError,
                    "{} since the directory contents could not be acquired due to an unknown failure. [{e:?}]", msg);
            }
        };

        Ok(entries
            .iter()
            .filter(|entry| {
                let metadata = entry.metadata();
                metadata.file_type() == FileType::File && metadata.permission() != INIT_PERMISSIONS
            })
            .filter_map(|entry| config.extract_name_from_file(entry.name()))
            .collect())
    }

    fn does_exist_cfg(
        storage_name: &FileName,
        config: &Configuration,
    ) -> Result<bool, NamedConceptDoesExistError> {
        let msg = format!("Unable to check if storage \"{storage_name}\" exists");
        let origin = "static_storage::file::Storage::does_exist_cfg()";

        let adjusted_path = config.path_for(storage_name);

        let does_exist = || match File::does_exist(&adjusted_path) {
            Ok(file) => Ok(file),
            Err(MetadataFromPathError::InsufficientPermissions) => {
                fail!(from origin, with NamedConceptDoesExistError::InsufficientPermissions,
                        "{} due to insufficient permissions to verify the existence of the underlying file.", msg);
            }
            Err(e) => {
                fail!(from origin, with NamedConceptDoesExistError::InternalError,
                    "{} due to an unknown failure while determing the existence of the underlying file. [{e:?}]", msg);
            }
        };

        if !does_exist()? {
            return Ok(false);
        }

        let file = match FileBuilder::new(&adjusted_path).open_existing(AccessMode::Read) {
            Ok(file) => file,
            Err(FileOpenError::FileDoesNotExist) => return Ok(false),
            Err(FileOpenError::InsufficientPermissions) => {
                fail!(from origin, with NamedConceptDoesExistError::InsufficientPermissions,
                    "{} due to insufficient permissions to read the underlying file.", msg);
            }
            Err(FileOpenError::Interrupt) => {
                fail!(from origin, with NamedConceptDoesExistError::Interrupt,
                    "{} since an interrupt signal was raised.", msg);
            }
            Err(e) => {
                fail!(from origin, with NamedConceptDoesExistError::InternalError,
                    "{} due to an internal error while reading the underlying file. [{e:?}]", msg);
            }
        };

        let metadata = file.metadata();
        if metadata.is_err() {
            if !does_exist()? {
                return Ok(false);
            }

            fail!(from origin, with NamedConceptDoesExistError::UnderlyingResourcesCorrupted,
                "{} due to an internal failure ({:?}) while acquiring underlying file information, is static storage in a corrupted state?",
                msg, metadata.err().unwrap());
        }
        let metadata = metadata.unwrap();

        if metadata.file_type() == FileType::File && metadata.permission() != INIT_PERMISSIONS {
            return Ok(true);
        }

        fail!(from origin, with NamedConceptDoesExistError::UnderlyingResourcesBeingSetUp,
                "{} since the underlying resources are currently being created or the creation process hangs.", msg);
    }

    fn remove_path_hint(value: &Path) -> Result<(), NamedConceptPathHintRemoveError> {
        crate::named_concept::remove_path_hint(value)
    }
}

#[derive(Debug)]
pub struct StorageView {
    content: Vec<u8>,
}

impl Abandonable for StorageView {
    unsafe fn abandon_in_place(_this: NonNull<Self>) {}
}

impl crate::static_storage::StaticStorageView for StorageView {
    fn len(&self) -> u64 {
        self.content.len() as u64
    }

    fn is_empty(&self) -> bool {
        self.content.is_empty()
    }

    fn read(&self, content: &mut [u8]) -> Result<(), StaticStorageReadError> {
        let msg = "Unable to read from static storage";
        let len = self.content.len();

        if len > content.len() {
            fail!(from self, with StaticStorageReadError::BufferTooSmall,
                "{} since a buffer with a size of a least {} bytes is required to read the file but a buffer of size {} bytes was provided.",
                msg, len, content.len());
        }

        content[..len].copy_from_slice(&self.content);
        Ok(())
    }
}

impl crate::static_storage::StaticStorage for Storage {
    type Builder = Builder;
    type Locked = Locked;
    type View = StorageView;

    fn view(&self) -> &Self::View {
        &self.view
    }

    fn release_ownership(&self) {
        self.has_ownership.store(false, Ordering::Relaxed);
    }

    fn acquire_ownership(&self) {
        self.has_ownership.store(true, Ordering::Relaxed);
    }
}

impl crate::static_storage::StaticStorageView for Storage {
    fn is_empty(&self) -> bool {
        self.view.is_empty()
    }

    fn len(&self) -> u64 {
        self.view.len()
    }

    fn read(&self, content: &mut [u8]) -> Result<(), StaticStorageReadError> {
        self.view.read(content)
    }
}

/// Creates [`Storage`] or [`Locked`], a static storage that is not yet set. When
/// [`Builder::has_ownership()`] is set the constructs owns the static storage and removes it
/// when it goes out of scope.
#[derive(Debug)]
pub struct Builder {
    storage_name: FileName,
    has_ownership: bool,
    config: Configuration,
}

impl crate::named_concept::NamedConceptBuilder<Storage> for Builder {
    fn new(storage_name: &FileName) -> Self {
        Self {
            storage_name: *storage_name,
            has_ownership: true,
            config: <Configuration as Default>::default(),
        }
    }

    fn config(mut self, config: &Configuration) -> Self {
        self.config = config.clone();
        self
    }
}

impl Builder {
    fn create_staging_storage(&self) -> Result<Locked, StaticStorageCreateError> {
        let id = iceoryx2_bb_posix::unique_system_id::UniqueSystemId::new()
            .map_err(|_| StaticStorageCreateError::InternalError)?;
        let name = FileName::new(format!("{id}").as_bytes())
            .map_err(|_| StaticStorageCreateError::InternalError)?;
        let config = self
            .config
            .clone()
            .suffix(&FileName::new(b".creation_tmp").unwrap());
        Builder::new(&name)
            .config(&config)
            .has_ownership(true)
            .create_locked()
    }
}

impl crate::static_storage::StaticStorageBuilder<Storage> for Builder {
    fn has_ownership(mut self, value: bool) -> Self {
        self.has_ownership = value;
        self
    }

    fn create(self, contents: &[u8]) -> Result<Storage, StaticStorageCreateError> {
        // Do not expose the reserved final name before its contents and final
        // permissions are complete. A creator killed during initialization can
        // leave only a private staging file, never a permanently locked service.
        let temporary = self
            .create_staging_storage()?
            .unlock(contents)
            .map_err(|_| StaticStorageCreateError::Write)?;
        let source = temporary.config.path_for(&temporary.name);
        let destination = self.config.path_for(&self.storage_name);
        match File::publish(&source, &destination) {
            Ok(()) => (),
            Err(FileCreationError::FileAlreadyExists) => {
                return Err(StaticStorageCreateError::AlreadyExists);
            }
            Err(FileCreationError::InsufficientPermissions) => {
                return Err(StaticStorageCreateError::InsufficientPermissions);
            }
            Err(FileCreationError::Interrupt) => return Err(StaticStorageCreateError::Interrupt),
            Err(_) => return Err(StaticStorageCreateError::InternalError),
        }
        temporary.release_ownership();
        Ok(Storage {
            name: self.storage_name,
            config: self.config,
            has_ownership: AtomicBool::new(self.has_ownership),
            view: StorageView {
                content: contents.to_vec(),
            },
        })
    }

    fn create_locked(self) -> Result<Locked, StaticStorageCreateError> {
        // create root directory before File
        let msg = format!("Unable to create root directory \"{}\"", self.config.path);
        if !matches!(Directory::does_exist(&self.config.path), Ok(true)) {
            match Directory::create(&self.config.path, DIR_PERMISSIONS) {
                Ok(_) | Err(DirectoryCreateError::DirectoryAlreadyExists) => (),
                #[cfg(feature = "dev_permissions")]
                Err(DirectoryCreateError::InsufficientPermissions)
                | Err(DirectoryCreateError::DirectoryOpenError(
                    DirectoryOpenError::InsufficientPermissions,
                )) => {
                    fail!(from self, with StaticStorageCreateError::InitializationNotYetFinalized,
                        "{} since another process has not yet set the final permissions of the directory.", msg);
                }
                Err(e) => {
                    fail!(from self, with StaticStorageCreateError::RootDirectoryCreationFailure,
                        "{} due to a failure while creating the service root directory ({:?}).", msg, e);
                }
            }
            trace!(from self, "Created service root directory \"{}\" since it did not exist before.", self.config.path);
        }

        // create File
        let file = match FileBuilder::new(&self.config.path_for(&self.storage_name))
            .creation_mode(CreationMode::CreateExclusive)
            .permission(INIT_PERMISSIONS)
            .create()
        {
            Ok(file) => file,
            Err(FileCreationError::FileAlreadyExists) => {
                fail!(from self,
                      with StaticStorageCreateError::AlreadyExists,
                      "{} since the underlying file already exists.", msg);
            }
            #[cfg(feature = "dev_permissions")]
            Err(FileCreationError::InsufficientPermissions) => {
                fail!(from self,
                    with StaticStorageCreateError::InitializationNotYetFinalized,
                    "{} since another process has not yet set the final permissions of the directory.", msg);
            }
            #[cfg(not(feature = "dev_permissions"))]
            Err(FileCreationError::InsufficientPermissions) => {
                fail!(from self,
                    with StaticStorageCreateError::InsufficientPermissions,
                    "{} due to insufficient permissions.", msg);
            }
            Err(FileCreationError::Interrupt) => {
                fail!(from self,
                    with StaticStorageCreateError::Interrupt,
                    "{} since an interrupt signal was raised.", msg);
            }
            Err(e) => {
                fail!(from self,
                    with StaticStorageCreateError::InternalError,
                    "{} due to an internal error. [{e:?}]", msg);
            }
        };

        Ok(Locked {
            static_storage: Storage {
                name: self.storage_name,
                config: self.config,
                has_ownership: AtomicBool::new(self.has_ownership),
                view: StorageView {
                    content: Vec::new(),
                },
            },
            file,
        })
    }

    fn open(self, timeout: Duration) -> Result<Storage, StaticStorageOpenError> {
        let msg = "Unable to open static storage";
        let origin = "static_storage::File::Builder::open()";

        let file = match FileBuilder::new(&self.config.path_for(&self.storage_name))
            .open_existing(AccessMode::Read)
        {
            Ok(file) => file,
            Err(FileOpenError::FileDoesNotExist) => {
                fail!(from origin,
                      with StaticStorageOpenError::DoesNotExist,
                      "{} due to a failure while opening the file.", msg);
            }
            Err(FileOpenError::InsufficientPermissions) => {
                fail!(from origin,
                      with StaticStorageOpenError::InsufficientPermissions,
                      "{} due to insufficient permissions to open the file.", msg);
            }
            Err(FileOpenError::Interrupt) => {
                fail!(from origin,
                    with StaticStorageOpenError::Interrupt,
                    "{} since an interrupt signal was received.", msg);
            }
            Err(e) => {
                fail!(from origin,
                    with StaticStorageOpenError::InternalError,
                    "{} since an unknown failure occurred. [{e:?}]", msg);
            }
        };

        let mut wait_for_read_access = fail!(from self,
            when AdaptiveWaitBuilder::new()
                    .strategy(AdaptiveWaitStrategy::FixedTicks(Duration::from_millis(1)))
                    .create(),
            with StaticStorageOpenError::InternalError,
            "{} since the AdaptiveWait could not be initialized.", msg);

        let mut elapsed_time = Duration::ZERO;

        loop {
            let metadata = match file.metadata() {
                Ok(metadata) => metadata,
                Err(e) => {
                    fail!(from origin, with StaticStorageOpenError::InternalError,
                          "{} due to a failure while reading the files metadata. [{e:?}]", msg);
                }
            };

            if metadata.permission() == INIT_PERMISSIONS {
                if elapsed_time > timeout {
                    fail!(from origin,
                        with StaticStorageOpenError::InitializationNotYetFinalized,
                        "{} since the static storage is still being created (in locked  state), try later.",
                        msg);
                }

                elapsed_time = fail!(from self,
                    when wait_for_read_access.wait(),
                    with StaticStorageOpenError::InternalError,
                    "{} since the adaptive wait call failed.", msg);
            } else {
                let mut content = vec![0u8; metadata.size() as usize];
                match file.read(&mut content) {
                    Ok(bytes_read) if bytes_read == metadata.size() => (),
                    Err(FileReadError::Interrupt) => {
                        fail!(from origin, with StaticStorageOpenError::Interrupt,
                            "{} since an interrupt signal was raised while reading the contents.", msg);
                    }
                    v => {
                        fail!(from origin, with StaticStorageOpenError::InternalError,
                            "{} since the contents could not be read. [{v:?}]", msg);
                    }
                }
                return Ok(Storage {
                    name: self.storage_name,
                    config: self.config,
                    has_ownership: AtomicBool::new(self.has_ownership),
                    view: StorageView { content },
                });
            }
        }
    }
}

#[cfg(all(test, feature = "std"))]
mod atomic_creation_tests {
    use super::*;
    fn config() -> Configuration {
        let id = iceoryx2_bb_posix::unique_system_id::UniqueSystemId::new().unwrap();
        Configuration::default().prefix(&FileName::new(format!("atomic_{id}_").as_bytes()).unwrap())
    }
    #[test]
    fn abandoned_staging_file_never_reserves_the_public_name() {
        let config = config();
        let name = FileName::new(b"service").unwrap();
        let builder = Builder::new(&name).config(&config);
        let mut staging = builder.create_staging_storage().unwrap();
        staging.file.write(b"incomplete configuration").unwrap();
        staging.file.sync_all().unwrap();
        let staging_name = staging.static_storage.name;
        let staging_config = staging.static_storage.config.clone();
        staging.abandon();
        assert!(Storage::list_cfg(&config).unwrap().is_empty());
        assert_eq!(
            Builder::new(&name)
                .config(&config)
                .open(Duration::ZERO)
                .unwrap_err(),
            StaticStorageOpenError::DoesNotExist
        );
        let storage = builder.create(b"complete configuration").unwrap();
        let mut bytes = vec![0; storage.len() as usize];
        storage.read(&mut bytes).unwrap();
        assert_eq!(bytes, b"complete configuration");
        // Remove only the private resource deliberately abandoned by this test.
        assert!(unsafe { Storage::remove_cfg(&staging_name, &staging_config) }.unwrap());
    }
    #[test]
    fn publishing_does_not_replace_an_existing_storage() {
        let config = config();
        let name = FileName::new(b"service").unwrap();
        let first = Builder::new(&name)
            .config(&config)
            .create(b"winner")
            .unwrap();
        assert_eq!(
            Builder::new(&name)
                .config(&config)
                .create(b"loser")
                .unwrap_err(),
            StaticStorageCreateError::AlreadyExists
        );
        let opened = Builder::new(&name)
            .config(&config)
            .has_ownership(false)
            .open(Duration::ZERO)
            .unwrap();
        let mut bytes = vec![0; opened.len() as usize];
        opened.read(&mut bytes).unwrap();
        assert_eq!(bytes, b"winner");
        drop(first);
    }
}
