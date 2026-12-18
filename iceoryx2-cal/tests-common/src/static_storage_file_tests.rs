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

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use core::time::Duration;

use iceoryx2_bb_container::semantic_string::*;
use iceoryx2_bb_posix::config::*;
use iceoryx2_bb_posix::directory::Directory;
use iceoryx2_bb_posix::file::*;
#[cfg(feature = "dev_permissions")]
use iceoryx2_bb_posix::file_descriptor::FileDescriptorManagement;
use iceoryx2_bb_posix::testing::generate_file_path;
#[cfg(feature = "dev_permissions")]
use iceoryx2_bb_posix::user::User;
use iceoryx2_bb_system_types::file_name::FileName;
use iceoryx2_bb_system_types::file_path::FilePath;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_cal::static_storage::file::*;
use iceoryx2_cal::static_storage::{StaticStorageCreateError, StaticStorageOpenError};
use iceoryx2_cal::testing::*;

#[test]
fn custom_suffix_works() {
    let storage_name = generate_file_path().file_name();
    let config = unsafe {
        generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>()
            .suffix(&FileName::new_unchecked(b".blubbme"))
    };

    let content = "some storage content".to_string();

    let storage_guard = Builder::new(&storage_name)
        .config(&config)
        .create(content.as_bytes())
        .unwrap();
    assert_that!(*storage_guard.name(), eq storage_name);

    let storage_reader = Builder::new(&storage_name)
        .config(&config)
        .open(Duration::ZERO)
        .unwrap();
    assert_that!(*storage_reader.name(), eq storage_name);

    let content_len = content.len() as u64;
    assert_that!(storage_reader, len content_len);

    let mut read_content = String::from_utf8(vec![b' '; content.len()]).unwrap();
    storage_reader
        .read(unsafe { read_content.as_mut_vec() }.as_mut_slice())
        .unwrap();
    assert_that!(read_content, eq content);
}

#[test]
fn path_is_created_when_it_does_not_exist() {
    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>();
    let content = "some more funky content".to_string();
    let non_existing_path =
        FilePath::from_path_and_file(&TEST_DIRECTORY, &generate_file_path().file_name()).unwrap();

    Directory::remove(&non_existing_path.into()).ok();
    let config = config.path_hint(&non_existing_path.into());

    let storage_guard = Builder::new(&storage_name)
        .config(&config)
        .create(content.as_bytes());
    assert_that!(storage_guard, is_ok);

    let storage_reader = Builder::new(&storage_name)
        .config(&config)
        .open(Duration::ZERO)
        .unwrap();
    assert_that!(*storage_reader.name(), eq storage_name);

    let content_len = content.len() as u64;
    assert_that!(storage_reader, len content_len);

    let mut read_content = String::from_utf8(vec![b' '; content.len()]).unwrap();
    storage_reader
        .read(unsafe { read_content.as_mut_vec() }.as_mut_slice())
        .unwrap();
    assert_that!(read_content, eq content);
}

#[test]
fn custom_path_and_suffix_list_storage_works() {
    const NUMBER_OF_STORAGES: u64 = 12;
    let config = unsafe {
        generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>()
            .suffix(&FileName::new_unchecked(b".blubbme"))
    }
    .path_hint(
        &FilePath::from_path_and_file(&TEST_DIRECTORY, &FileName::new(b"non_existing").unwrap())
            .unwrap()
            .into(),
    );

    let content = "some storage content".to_string();

    let mut storages = vec![];
    for _i in 0..NUMBER_OF_STORAGES {
        let storage_name = generate_file_path().file_name();
        storages.push(
            Builder::new(&storage_name)
                .config(&config)
                .create(content.as_bytes())
                .unwrap(),
        );
    }

    let mut some_files = vec![];
    for _i in 0..NUMBER_OF_STORAGES {
        let storage_name =
            FilePath::from_path_and_file(&TEST_DIRECTORY, &generate_file_path().file_name())
                .unwrap();
        FileBuilder::new(&storage_name)
            .creation_mode(CreationMode::PurgeAndCreate)
            .create()
            .unwrap();
        some_files.push(storage_name);
    }

    let contents = Storage::list_cfg(&config).unwrap();
    assert_that!(contents, len NUMBER_OF_STORAGES as usize);

    let contains = |s| {
        for entry in &storages {
            if *entry.name() == s {
                return true;
            }
        }
        false
    };

    for entry in contents {
        assert_that!(contains(entry), eq true);
    }

    for file in &some_files {
        File::remove(file).unwrap();
    }
}

#[cfg(feature = "dev_permissions")]
#[test]
fn create_fails_when_the_missing_directory_cannot_be_created_in_a_read_only_directory() {
    if User::from_self().unwrap().uid().value() == 0 {
        return;
    }

    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>();
    let read_only_directory = generate_file_path().into();
    let mut directory =
        Directory::create(&read_only_directory, Permission::OWNER_READ_EXEC).unwrap();

    let mut missing_directory = read_only_directory;
    missing_directory
        .add_path_entry(&FileName::new(b"sub").unwrap().into())
        .unwrap();
    let config = config.path_hint(&missing_directory);

    let result = Builder::new(&storage_name)
        .config(&config)
        .create(b"content");

    directory.set_permission(Permission::OWNER_ALL).unwrap();
    Directory::remove(&read_only_directory).unwrap();

    assert_that!(result, is_err);
    assert_that!(result.err().unwrap(), eq StaticStorageCreateError::InitializationNotYetFinalized);
}

#[cfg(feature = "dev_permissions")]
#[test]
fn create_fails_when_the_file_cannot_be_created_in_a_read_only_directory() {
    if User::from_self().unwrap().uid().value() == 0 {
        return;
    }

    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>();
    let read_only_directory = generate_file_path().into();
    let mut directory =
        Directory::create(&read_only_directory, Permission::OWNER_READ_EXEC).unwrap();
    let config = config.path_hint(&read_only_directory);

    let result = Builder::new(&storage_name)
        .config(&config)
        .create(b"content");

    directory.set_permission(Permission::OWNER_ALL).unwrap();
    Directory::remove(&read_only_directory).unwrap();

    assert_that!(result, is_err);
    assert_that!(result.err().unwrap(), eq StaticStorageCreateError::InitializationNotYetFinalized);
}

#[test]
fn unfinished_staging_file_does_not_reserve_the_public_name() {
    let config = generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>();
    let name = generate_file_path().file_name();
    let staging_config = config
        .clone()
        .suffix(&FileName::new(b".creation_tmp").unwrap());

    // Model an unfinished staging file in the same directory and keep its
    // ownership guard so the fixture is removed even if an assertion fails.
    let staging = Builder::new(&name)
        .config(&staging_config)
        .create_locked()
        .unwrap();

    assert_that!(File::does_exist(&staging_config.path_for(&name)).unwrap(), eq true);
    assert_that!(Storage::list_cfg(&config).unwrap(), len 0);
    assert_that!(
        Builder::new(&name).config(&config).open(Duration::ZERO).unwrap_err(),
        eq StaticStorageOpenError::DoesNotExist
    );

    let _storage = Builder::new(&name)
        .config(&config)
        .create(b"complete configuration")
        .unwrap();
    let opened = Builder::new(&name)
        .config(&config)
        .has_ownership(false)
        .open(Duration::ZERO)
        .unwrap();
    let mut bytes = vec![0; opened.len() as usize];
    opened.read(&mut bytes).unwrap();
    assert_that!(bytes.as_slice(), eq b"complete configuration".as_slice());
    assert_that!(File::does_exist(&staging_config.path_for(&name)).unwrap(), eq true);
    drop(staging);
}

#[test]
fn publishing_does_not_replace_an_existing_storage() {
    let config = generate_isolated_config::<<Storage as NamedConceptMgmt>::Configuration>();
    let path = generate_file_path().into();
    let directory = Directory::create(&path, Permission::OWNER_ALL).unwrap();
    directory.acquire_ownership();
    let config = config.path_hint(&path);
    let name = generate_file_path().file_name();
    let _first = Builder::new(&name)
        .config(&config)
        .create(b"winner")
        .unwrap();
    assert_that!(
        Builder::new(&name).config(&config).create(b"loser").unwrap_err(),
        eq StaticStorageCreateError::AlreadyExists
    );
    let opened = Builder::new(&name)
        .config(&config)
        .has_ownership(false)
        .open(Duration::ZERO)
        .unwrap();
    let mut bytes = vec![0; opened.len() as usize];
    opened.read(&mut bytes).unwrap();
    assert_that!(bytes.as_slice(), eq b"winner".as_slice());
    // Neither a successful publication nor a losing contender should leave a staging file.
    let entries = directory.contents().unwrap();
    assert_that!(entries, len 1);
    assert_that!(*entries[0].name(), eq config.path_for(&name).file_name());
}
