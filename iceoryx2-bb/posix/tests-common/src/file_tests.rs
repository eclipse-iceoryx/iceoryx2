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

use iceoryx2_bb_derive_macros::ZeroCopySend;
use iceoryx2_bb_elementary_traits::plain_old_data_without_padding::PlainOldDataWithoutPadding;
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_bb_elementary_traits::zeroable::Zeroable;
#[cfg(target_os = "linux")]
use iceoryx2_bb_posix::directory::Directory;
use iceoryx2_bb_posix::file::*;
use iceoryx2_bb_posix::file_descriptor::*;
use iceoryx2_bb_posix::testing::create_test_directory;
use iceoryx2_bb_posix::testing::generate_file_path;
#[cfg(target_os = "linux")]
use iceoryx2_bb_posix::user::User;
use iceoryx2_bb_system_types::file_path::FilePath;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing::test_requires;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_pal_posix::posix;
use iceoryx2_pal_posix::posix::Errno;
use iceoryx2_pal_posix::posix::POSIX_SUPPORT_PERMISSIONS;
use iceoryx2_pal_posix::posix::POSIX_SUPPORT_USERS_AND_GROUPS;

struct TestFixture {
    file: FilePath,
}

impl TestFixture {
    fn new() -> TestFixture {
        create_test_directory();
        let file = generate_file_path();
        File::remove(&file).ok();
        TestFixture { file }
    }

    fn file(&self) -> &FilePath {
        &self.file
    }

    fn create_file(&self, name: &FilePath) -> File {
        let file = FileBuilder::new(name)
            .creation_mode(CreationMode::PurgeAndCreate)
            .create();

        assert_that!(file, is_ok);
        file.unwrap()
    }

    fn open_file(&self, name: &FilePath) -> File {
        let file = FileBuilder::new(name).open_existing(AccessMode::ReadWrite);

        assert_that!(file, is_ok);
        file.unwrap()
    }
}

impl Drop for TestFixture {
    fn drop(&mut self) {
        File::remove(self.file()).expect("failed to cleanup test file");
    }
}

#[test]
pub fn opening_non_existing_file_fails() {
    let test = TestFixture::new();
    let result = FileBuilder::new(test.file()).open_existing(AccessMode::ReadWrite);

    assert_that!(result, is_err);
    assert_that!(result.err().unwrap(), eq FileOpenError::FileDoesNotExist);
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[test]
pub fn publishing_a_missing_source_reports_enoent_without_creating_destination() {
    let source = TestFixture::new();
    let destination = TestFixture::new();

    assert_that!(
        File::publish(source.file(), destination.file()),
        eq Err(FileCreationError::UnknownError(Errno::ENOENT as i32))
    );
    assert_that!(File::does_exist(destination.file()).unwrap(), eq false);
}

#[cfg(all(target_os = "windows", feature = "std"))]
#[test]
pub fn publication_can_be_retried_after_the_source_handle_closes() {
    use std::os::windows::fs::OpenOptionsExt;

    const PAYLOAD: &[u8] = b"publication retry";
    let source = TestFixture::new();
    let destination = TestFixture::new();
    {
        let mut file = source.create_file(source.file());
        assert_that!(file.write(PAYLOAD).unwrap(), eq PAYLOAD.len() as u64);
    }

    // Without delete sharing, Windows cannot rename the file while this handle is open.
    let handle = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(source.file().as_str())
        .unwrap();
    let failed = File::publish(source.file(), destination.file());
    drop(handle);

    assert_that!(failed, is_err);
    assert_that!(File::does_exist(source.file()).unwrap(), eq true);
    assert_that!(File::does_exist(destination.file()).unwrap(), eq false);

    File::publish(source.file(), destination.file()).unwrap();
    assert_that!(File::does_exist(source.file()).unwrap(), eq false);
    let published = destination.open_file(destination.file());
    let mut bytes = [0; PAYLOAD.len()];
    assert_that!(published.read(&mut bytes).unwrap(), eq PAYLOAD.len() as u64);
    assert_that!(bytes.as_slice(), eq PAYLOAD);
}

#[cfg(target_os = "linux")]
#[test]
pub fn publishing_into_a_read_only_directory_leaves_the_source_intact() {
    if User::from_self().unwrap().uid().value() == 0 {
        return;
    }

    let source = TestFixture::new();
    let _file = source.create_file(source.file());
    let read_only_path = generate_file_path().into();
    let mut directory = Directory::create(&read_only_path, Permission::OWNER_READ_EXEC).unwrap();
    directory.acquire_ownership();
    let destination =
        FilePath::from_path_and_file(&read_only_path, &source.file().file_name()).unwrap();

    let result = File::publish(source.file(), &destination);
    directory.set_permission(Permission::OWNER_ALL).unwrap();

    assert_that!(result, eq Err(FileCreationError::InsufficientPermissions));
    assert_that!(File::does_exist(source.file()).unwrap(), eq true);
    assert_that!(File::does_exist(&destination).unwrap(), eq false);
}

#[cfg(target_os = "linux")]
#[test]
pub fn publishing_a_directory_is_rejected_without_creating_destination() {
    let source = generate_file_path();
    let directory = Directory::create(&source.into(), Permission::OWNER_ALL).unwrap();
    directory.acquire_ownership();
    let destination = TestFixture::new();

    assert_that!(
        File::publish(&source, destination.file()),
        eq Err(FileCreationError::InsufficientPermissions)
    );
    assert_that!(Directory::does_exist(directory.path()).unwrap(), eq true);
    assert_that!(File::does_exist(destination.file()).unwrap(), eq false);
}

#[test]
pub fn creating_non_existing_file_succeeds() {
    let test = TestFixture::new();
    let result = FileBuilder::new(test.file())
        .creation_mode(CreationMode::CreateExclusive)
        .create();

    assert_that!(result, is_ok);
}

#[test]
pub fn creating_existing_file_fails() {
    let test = TestFixture::new();

    test.create_file(test.file());

    let result = FileBuilder::new(test.file())
        .creation_mode(CreationMode::CreateExclusive)
        .create();

    assert_that!(result, is_err);
    assert_that!(result.err().unwrap(), eq FileCreationError::FileAlreadyExists);
}

#[test]
pub fn purge_and_create_non_existing_file_succeeds() {
    let test = TestFixture::new();

    let result = FileBuilder::new(test.file())
        .creation_mode(CreationMode::PurgeAndCreate)
        .create();

    assert_that!(result, is_ok);
}

#[test]
pub fn purge_and_create_existing_file_succeeds() {
    let test = TestFixture::new();
    test.create_file(test.file());

    let result = FileBuilder::new(test.file())
        .creation_mode(CreationMode::PurgeAndCreate)
        .create();

    assert_that!(result, is_ok);
}

#[test]
pub fn open_or_create_with_existing_file_succeeds() {
    let test = TestFixture::new();

    test.create_file(test.file());

    let result = FileBuilder::new(&test.file)
        .creation_mode(CreationMode::OpenOrCreate)
        .create();

    assert_that!(result, is_ok);
}

#[test]
pub fn open_or_create_with_non_existing_file_succeeds() {
    let test = TestFixture::new();

    let result = FileBuilder::new(&test.file)
        .creation_mode(CreationMode::OpenOrCreate)
        .create();

    assert_that!(result, is_ok);
}

#[test]
pub fn creating_file_applies_additional_settings() {
    test_requires!(POSIX_SUPPORT_PERMISSIONS && POSIX_SUPPORT_USERS_AND_GROUPS);

    let test = TestFixture::new();

    let file = FileBuilder::new(&test.file)
        .creation_mode(CreationMode::OpenOrCreate)
        .permission(Permission::OWNER_READ)
        .create();

    assert_that!(file, is_ok);

    let file = file.ok().unwrap();
    assert_that!(
        file.metadata().unwrap().permission(), eq
        Permission::OWNER_READ
    );
}

#[test]
pub fn simple_read_write_works() {
    let test = TestFixture::new();
    let mut file = test.create_file(&test.file);

    let mut content = "oh look what is in the file \n in in that line \t fuuu".to_string();
    let result = file.write(unsafe { content.as_mut_vec() }.as_slice());
    assert_that!(file.sync_all(), is_ok);

    assert_that!(result, is_ok);
    assert_that!(content, len result.ok().unwrap() as usize);

    let mut read_content = String::new();
    assert_that!(file.seek(0), is_ok);
    let result = file.read_to_string(&mut read_content);
    assert_that!(result, is_ok);
    assert_that!(content, len result.ok().unwrap() as usize);

    assert_that!(content, eq read_content);
}

#[test]
pub fn write_appends_content_to_file() {
    let test = TestFixture::new();
    let mut file = test.create_file(&test.file);

    assert_that!(file.write(b"another file bytes the dust\n"), is_ok);
    assert_that!(
        file.write(b"a horse with a blanket does not require shoes"),
        is_ok
    );
    assert_that!(file.sync_all(), is_ok);
    assert_that!(file.seek(0), is_ok);

    let mut read_content = String::new();
    let result = file.read_to_string(&mut read_content);
    assert_that!(result, is_ok);
    assert_that!(read_content.as_bytes(), eq b"another file bytes the dust\na horse with a blanket does not require shoes");
}

#[test]
pub fn multiple_read_calls_move_file_cursor() {
    let test = TestFixture::new();
    let mut file = test.create_file(&test.file);

    assert_that!(file.write(b"hakuna matata"), is_ok);
    assert_that!(file.sync_all(), is_ok);
    assert_that!(file.seek(0), is_ok);

    let mut buffer = [0u8; 1];
    assert_that!(file.read(&mut buffer), is_ok);
    assert_that!(buffer[0], eq b'h');

    assert_that!(file.read(&mut buffer), is_ok);
    assert_that!(buffer[0], eq b'a');

    assert_that!(file.read(&mut buffer), is_ok);
    assert_that!(buffer[0], eq b'k');
}

#[test]
pub fn read_line_works() {
    let test = TestFixture::new();
    let mut file = test.create_file(&test.file);

    assert_that!(
        file.write(b"whatever you do\nwherever you go\ndo not forget your towel!"),
        is_ok
    );
    assert_that!(file.sync_all(), is_ok);
    assert_that!(file.seek(0), is_ok);

    let mut buffer = String::new();
    assert_that!(file.read_line_to_string(&mut buffer), is_ok);
    assert_that!(buffer, eq "whatever you do");
    buffer.clear();

    assert_that!(file.read_line_to_string(&mut buffer), is_ok);
    assert_that!(buffer, eq "wherever you go");
    buffer.clear();

    assert_that!(file.read_line_to_string(&mut buffer), is_ok);
    assert_that!(buffer, eq "do not forget your towel!");
}

#[test]
pub fn two_file_objects_read_work_with_ranges_in_same_file() {
    let test = TestFixture::new();
    let mut file_a = test.create_file(&test.file);
    let mut file_b = test.open_file(&test.file);

    let mut content = "hello".to_string();
    let result = file_a.write(unsafe { content.as_mut_vec() }.as_slice());
    assert_that!(result, is_ok);
    assert_that!(content, len result.ok().unwrap() as usize);

    let mut content = "world".to_string();
    let result = file_b.write_at(2, unsafe { content.as_mut_vec() }.as_slice());
    assert_that!(result, is_ok);
    assert_that!(content, len result.ok().unwrap() as usize);

    let mut read_content = String::new();
    let result = file_a.read_range_to_string(1, 7, &mut read_content);
    assert_that!(result, is_ok);
    assert_that!(result.ok().unwrap(), eq 6);

    assert_that!("eworld", eq read_content);
}

#[test]
pub fn created_file_does_exist() -> Result<(), FileError> {
    let test = TestFixture::new();
    test.create_file(&test.file);

    assert_that!(File::does_exist(&test.file)?, eq true);
    Ok(())
}

#[test]
pub fn truncate_works() -> Result<(), FileError> {
    const NEW_SIZE: usize = 192;
    let test = TestFixture::new();
    let mut sut = test.create_file(&test.file);
    assert_that!(sut.truncate(NEW_SIZE), is_ok);
    assert_that!(sut.metadata().unwrap().size(), eq NEW_SIZE as _);

    Ok(())
}

#[test]
pub fn non_existing_file_does_not_exist() -> Result<(), FileError> {
    let test = TestFixture::new();

    assert_that!(!File::does_exist(&test.file)?, eq true);
    Ok(())
}

#[test]
pub fn remove_returns_true_when_file_exists() -> Result<(), FileError> {
    let test = TestFixture::new();
    test.create_file(&test.file);

    assert_that!(File::remove(&test.file)?, eq true);
    Ok(())
}

#[test]
pub fn remove_returns_false_when_file_not_exists() -> Result<(), FileError> {
    let test = TestFixture::new();

    assert_that!(!File::remove(&test.file)?, eq true);
    Ok(())
}

#[test]
pub fn newly_created_file_is_removed_when_it_has_ownership() -> Result<(), FileError> {
    create_test_directory();
    let file_name = generate_file_path();

    let file = FileBuilder::new(&file_name)
        .has_ownership(true)
        .creation_mode(CreationMode::OpenOrCreate)
        .create()
        .unwrap();

    assert_that!(File::does_exist(&file_name)?, eq true);
    drop(file);
    assert_that!(File::does_exist(&file_name)?, eq false);

    Ok(())
}

#[test]
pub fn newly_created_file_has_not_ownership_by_default() -> Result<(), FileError> {
    create_test_directory();
    let file_name = generate_file_path();

    let file = FileBuilder::new(&file_name)
        .creation_mode(CreationMode::OpenOrCreate)
        .create()
        .unwrap();

    assert_that!(File::does_exist(&file_name)?, eq true);
    drop(file);
    assert_that!(File::does_exist(&file_name)?, eq true);

    File::remove(&file_name).unwrap();

    Ok(())
}

#[test]
pub fn opened_file_is_removed_when_it_has_ownership() -> Result<(), FileError> {
    create_test_directory();
    let file_name = generate_file_path();

    FileBuilder::new(&file_name)
        .creation_mode(CreationMode::OpenOrCreate)
        .create()
        .unwrap();

    let file = FileBuilder::new(&file_name)
        .has_ownership(true)
        .open_existing(AccessMode::ReadWrite)
        .unwrap();

    assert_that!(File::does_exist(&file_name)?, eq true);
    drop(file);
    assert_that!(File::does_exist(&file_name)?, eq false);

    Ok(())
}

#[test]
pub fn opened_file_has_not_ownership_by_default() -> Result<(), FileError> {
    create_test_directory();
    let file_name = generate_file_path();

    FileBuilder::new(&file_name)
        .creation_mode(CreationMode::OpenOrCreate)
        .create()
        .unwrap();

    let file = FileBuilder::new(&file_name)
        .open_existing(AccessMode::ReadWrite)
        .unwrap();

    assert_that!(File::does_exist(&file_name)?, eq true);
    drop(file);
    assert_that!(File::does_exist(&file_name)?, eq true);

    File::remove(&file_name).unwrap();

    Ok(())
}

#[test]
pub fn acquire_ownership_works() -> Result<(), FileError> {
    create_test_directory();
    let file_name = generate_file_path();

    let file = FileBuilder::new(&file_name)
        .creation_mode(CreationMode::OpenOrCreate)
        .create()
        .unwrap();

    file.acquire_ownership();

    assert_that!(File::does_exist(&file_name)?, eq true);
    drop(file);
    assert_that!(File::does_exist(&file_name)?, eq false);

    Ok(())
}

#[test]
pub fn release_ownership_works() -> Result<(), FileError> {
    create_test_directory();
    let file_name = generate_file_path();

    let file = FileBuilder::new(&file_name)
        .has_ownership(true)
        .creation_mode(CreationMode::OpenOrCreate)
        .create()
        .unwrap();

    file.release_ownership();

    assert_that!(File::does_exist(&file_name)?, eq true);
    drop(file);
    assert_that!(File::does_exist(&file_name)?, eq true);

    File::remove(&file_name).unwrap();

    Ok(())
}

#[derive(ZeroCopySend, PartialEq, Eq, Debug, Copy, Clone)]
#[repr(C)]
struct TestValue {
    value1: u64,
    value2: u64,
    value3: u64,
}

unsafe impl Zeroable for TestValue {}
unsafe impl PlainOldDataWithoutPadding for TestValue {}

#[derive(ZeroCopySend, PartialEq, Eq, Debug, Copy, Clone)]
#[repr(C)]
struct SmallTestValue {
    value1: u64,
    value2: u64,
}

unsafe impl Zeroable for SmallTestValue {}
unsafe impl PlainOldDataWithoutPadding for SmallTestValue {}

#[test]
pub fn simple_read_write_of_a_value_works() {
    let test = TestFixture::new();
    let value_written = TestValue {
        value1: 1111,
        value2: 222222,
        value3: 333333333,
    };
    let mut file = test.create_file(&test.file);

    file.write_val(&value_written).unwrap();
    assert_that!(file.sync_all(), is_ok);
    assert_that!(file.seek(0), is_ok);

    let value_read = file.read_val::<TestValue>().unwrap();

    assert_that!(value_written, eq value_read);
}

#[test]
pub fn simple_read_at_write_at_of_a_value_works() {
    const OFFSET: usize = 36;
    let test = TestFixture::new();
    let value_written = TestValue {
        value1: 55,
        value2: 6666,
        value3: 77777,
    };
    let mut file = test.create_file(&test.file);
    // write more bytes than OFFSET so that the offset position is available
    file.write(&[255u8; OFFSET * 2]).unwrap();

    file.write_val_at(OFFSET as u64, &value_written).unwrap();
    assert_that!(file.sync_all(), is_ok);

    let value_read = file.read_val_at::<TestValue>(OFFSET as u64).unwrap();

    assert_that!(value_written, eq value_read);
}

#[test]
pub fn when_file_does_not_contain_the_required_bytes_read_val_fails() {
    let test = TestFixture::new();
    let value_written = SmallTestValue {
        value1: 11171,
        value2: 2222722,
    };
    let mut file = test.create_file(&test.file);

    file.write_val(&value_written).unwrap();
    assert_that!(file.sync_all(), is_ok);
    assert_that!(file.seek(0), is_ok);

    assert_that!(file.read_val::<TestValue>().err(), eq Some(FileReadValError::FileSizeTooSmallToContainValue));
}

#[test]
pub fn when_file_does_not_contain_the_required_bytes_read_val_at_fails() {
    let test = TestFixture::new();
    let value_written = TestValue {
        value1: 129,
        value2: 8912389,
        value3: 81981,
    };
    let mut file = test.create_file(&test.file);

    file.write_val(&value_written).unwrap();
    assert_that!(file.sync_all(), is_ok);
    assert_that!(file.seek(0), is_ok);

    assert_that!(file.read_val_at::<TestValue>(1).err(), eq Some(FileReadValError::FileSizeTooSmallToContainValue));
}

#[test]
pub fn cannot_read_from_file_that_was_not_opened_with_read_access_mode() {
    let test = TestFixture::new();
    test.create_file(&test.file);
    let sut = FileBuilder::new(&test.file)
        .open_existing(AccessMode::Write)
        .unwrap();

    assert_that!(sut.access_mode(), eq AccessMode::Write);
    let mut buffer = [0u8; 8];
    assert_that!(sut.read(&mut buffer).err(), eq Some(FileReadError::OpenedWithoutReadAccessMode));
}

#[test]
pub fn cannot_write_to_file_that_was_not_opened_with_write_access_mode() {
    let test = TestFixture::new();
    test.create_file(&test.file);
    let mut sut = FileBuilder::new(&test.file)
        .open_existing(AccessMode::Read)
        .unwrap();

    assert_that!(sut.access_mode(), eq AccessMode::Read);
    let buffer = [0u8; 8];
    assert_that!(sut.write(&buffer).err(), eq Some(FileWriteError::OpenedWithoutWriteAccessMode));
}

#[test]
pub fn abandon_file_keeps_all_resources() {
    let test = TestFixture::new();
    let sut = FileBuilder::new(&test.file)
        .has_ownership(true)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let native_handle = unsafe { sut.file_descriptor().native_handle() };

    File::abandon(sut);

    assert_that!(File::does_exist(&test.file), eq Ok(true));

    let close_result = unsafe { posix::close(native_handle) };
    let errno = Errno::get();

    // the file descriptor should be closed even with a leak
    assert_that!(close_result, eq - 1);
    assert_that!(errno, eq Errno::EBADF);

    File::remove(&test.file).unwrap();
}
