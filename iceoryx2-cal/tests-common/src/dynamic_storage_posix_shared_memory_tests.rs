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

use core::time::Duration;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_bb_posix::clock::Time;
use iceoryx2_bb_posix::creation_mode::CreationMode;
use iceoryx2_bb_posix::file::AccessMode;
use iceoryx2_bb_posix::permission::Permission;
use iceoryx2_bb_posix::shared_memory::SharedMemoryBuilder;
use iceoryx2_bb_posix::testing::generate_file_path;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_cal::dynamic_storage::*;
use iceoryx2_cal::named_concept::*;
use iceoryx2_cal::testing::*;

const TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Debug)]
#[repr(C)]
struct TestData {}

unsafe impl ZeroCopySend for TestData {}
unsafe impl Send for TestData {}
unsafe impl Sync for TestData {}

#[test]
fn version_check_works() {
    type Sut = iceoryx2_cal::dynamic_storage::posix_shared_memory::Storage<TestData>;
    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Sut as NamedConceptMgmt>::Configuration>();
    let file_name = config.path_for(&storage_name).file_name();

    let raw_shm = SharedMemoryBuilder::new(&file_name)
        .creation_mode(CreationMode::PurgeAndCreate)
        .size(1234)
        .has_ownership(true)
        .create()
        .unwrap();

    unsafe {
        *(raw_shm.base_address().as_ptr() as *mut u64) = u64::MAX;
    }

    let sut = <Sut as DynamicStorage<TestData>>::Builder::new(&storage_name)
        .config(&config)
        .open(AccessMode::ReadWrite);

    assert_that!(sut, is_err);
    assert_that!(sut.err().unwrap(), eq DynamicStorageOpenError::VersionMismatch);
}

#[test]
fn write_only_segment_is_not_initialized() {
    type Sut = iceoryx2_cal::dynamic_storage::posix_shared_memory::Storage<TestData>;
    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Sut as NamedConceptMgmt>::Configuration>();
    let file_name = config.path_for(&storage_name).file_name();

    let _raw_shm = SharedMemoryBuilder::new(&file_name)
        .creation_mode(CreationMode::PurgeAndCreate)
        .size(1234)
        .has_ownership(true)
        .permission(Permission::OWNER_WRITE)
        .create()
        .unwrap();

    let sut = <Sut as DynamicStorage<TestData>>::Builder::new(&storage_name)
        .config(&config)
        .open(AccessMode::ReadWrite);

    assert_that!(sut, is_err);
    assert_that!(sut.err().unwrap(), eq DynamicStorageOpenError::InitializationNotYetFinalized);
}

#[test]
fn waiting_for_initialization_works() {
    type Sut = iceoryx2_cal::dynamic_storage::posix_shared_memory::Storage<TestData>;
    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Sut as NamedConceptMgmt>::Configuration>();
    let file_name = config.path_for(&storage_name).file_name();

    let _raw_shm = SharedMemoryBuilder::new(&file_name)
        .creation_mode(CreationMode::PurgeAndCreate)
        .size(1234)
        .has_ownership(true)
        .permission(Permission::OWNER_WRITE)
        .create()
        .unwrap();

    let start = Time::now().expect("failed to get current time");
    let sut = <Sut as DynamicStorage<TestData>>::Builder::new(&storage_name)
        .timeout(TIMEOUT)
        .config(&config)
        .open(AccessMode::ReadWrite);

    assert_that!(sut, is_err);
    assert_that!(sut.err().unwrap(), eq DynamicStorageOpenError::InitializationNotYetFinalized);
    assert_that!(start.elapsed().expect("failed to get elapsed time"), ge TIMEOUT);
}

#[cfg(target_os = "linux")]
#[test]
fn opening_zero_sized_segment_respects_timeout() {
    use iceoryx2_bb_container::semantic_string::SemanticString;
    use iceoryx2_bb_posix::file::{File, FileBuilder};
    use iceoryx2_bb_system_types::file_path::FilePath;

    type Sut = iceoryx2_cal::dynamic_storage::posix_shared_memory::Storage<TestData>;
    let storage_name = generate_file_path().file_name();
    let config = generate_isolated_config::<<Sut as NamedConceptMgmt>::Configuration>();
    let file_name = config.path_for(&storage_name).file_name();

    let mut path = b"/dev/shm/".to_vec();
    path.extend_from_slice(file_name.as_bytes());
    let path = FilePath::new(&path).unwrap();
    let _raw_shm = FileBuilder::new(&path)
        .has_ownership(true)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();
    assert_that!(File::does_exist(&path).unwrap(), eq true);

    let start = Time::now().expect("failed to get current time");
    let sut = <Sut as DynamicStorage<TestData>>::Builder::new(&storage_name)
        .timeout(TIMEOUT)
        .config(&config)
        .open(AccessMode::ReadWrite);

    assert_that!(sut, is_err);
    assert_that!(sut.err().unwrap(), eq DynamicStorageOpenError::InitializationNotYetFinalized);
    assert_that!(start.elapsed().expect("failed to get elapsed time"), ge TIMEOUT);
}
