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
use alloc::vec::Vec;

use iceoryx2_bb_concurrency::atomic::{AtomicBool, AtomicUsize, Ordering};
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_posix::barrier::*;
use iceoryx2_bb_posix::clock::{Time, nanosleep};
use iceoryx2_bb_posix::creation_mode::*;
use iceoryx2_bb_posix::file::*;
use iceoryx2_bb_posix::file_descriptor::*;
use iceoryx2_bb_posix::socket_ancillary::*;
use iceoryx2_bb_posix::testing::create_test_directory;
use iceoryx2_bb_posix::testing::generate_file_path;
use iceoryx2_bb_posix::thread::thread_scope;
use iceoryx2_bb_posix::unix_datagram_socket::*;
use iceoryx2_bb_system_types::file_path::FilePath;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing::test_requires;
use iceoryx2_bb_testing::watchdog::Watchdog;
use iceoryx2_bb_testing_macros::test;
use iceoryx2_pal_posix::posix;
use iceoryx2_pal_posix::posix::Errno;
use iceoryx2_pal_posix::posix::POSIX_SUPPORT_UNIX_DATAGRAM_SOCKETS_ANCILLARY_DATA;

pub const TIMEOUT: core::time::Duration = core::time::Duration::from_millis(100);

struct TestFixture {
    files: Vec<FilePath>,
}

impl TestFixture {
    fn new() -> TestFixture {
        TestFixture { files: vec![] }
    }

    fn create_file_with_content(&mut self, content: &mut String) -> File {
        let file_name = generate_file_path();
        let mut file = FileBuilder::new(&file_name)
            .creation_mode(CreationMode::PurgeAndCreate)
            .create()
            .unwrap();
        file.write(unsafe { content.as_mut_vec() }.as_slice())
            .unwrap();
        self.files.push(file_name);
        file
    }
}

impl Drop for TestFixture {
    fn drop(&mut self) {
        for file in &self.files {
            File::remove(file).expect("failed to cleanup test file");
        }
    }
}

#[test]
pub fn send_receive_works() {
    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    let send_data: Vec<u8> = vec![1u8, 3u8, 3u8, 7u8, 13u8, 37u8];
    sut_sender.try_send(send_data.as_slice()).unwrap();

    let mut receive_data: Vec<u8> = vec![0; 6];
    sut_receiver
        .blocking_receive(receive_data.as_mut_slice())
        .unwrap();

    assert_that!(send_data, eq receive_data);
}

#[test]
pub fn adjust_buffer_size_works() {
    create_test_directory();
    let socket_name = generate_file_path();
    let mut sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let mut sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    assert_that!(sut_receiver.set_receive_buffer_min_size(4096), is_ok);
    assert_that!(sut_receiver.get_receive_buffer_size().unwrap(), ge 4096);

    assert_that!(sut_sender.set_send_buffer_min_size(4096), is_ok);
    assert_that!(sut_sender.get_send_buffer_size().unwrap(), ge 4096);
}

#[test]
pub fn non_blocking_mode_returns_zero_when_nothing_was_received() {
    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let _sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    let mut receive_data: Vec<u8> = vec![0, 0, 0, 0];
    let result = sut_receiver.try_receive(receive_data.as_mut_slice());

    assert_that!(result, eq Ok(0));
}

#[test]
fn blocking_receive_blocks() {
    let _watchdog = Watchdog::new();

    create_test_directory();
    let socket_name = generate_file_path();
    let received_message = AtomicBool::new(false);
    let handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&handle).unwrap();
    let send_data: Vec<u8> = vec![1u8, 3u8, 3u8, 7u8, 13u8, 37u8];

    thread_scope(|s| {
        s.thread_builder()
            .spawn(|| {
                let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
                    .permission(Permission::OWNER_READ_WRITE)
                    .creation_mode(CreationMode::PurgeAndCreate)
                    .create()
                    .unwrap();
                barrier.wait();

                let mut receive_data: Vec<u8> = vec![0, 0, 0, 0, 0, 0];
                let result = sut_receiver.blocking_receive(receive_data.as_mut_slice());
                assert_that!(result, is_ok);
                assert_that!(result.unwrap(), eq send_data.len() as _);
                received_message.store(true, Ordering::Relaxed);
            })
            .expect("failed to spawn thread");

        barrier.wait();
        let sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
            .create()
            .unwrap();

        nanosleep(TIMEOUT).unwrap();
        let received_message_old = received_message.load(Ordering::Relaxed);
        sut_sender.try_send(send_data.as_slice()).unwrap();

        assert_that!(received_message_old, eq false);

        Ok(())
    })
    .expect("failed to spawn thread");

    assert_that!(received_message.load(Ordering::Relaxed), eq true);
}

#[test]
fn timed_receive_blocks_at_least_for_timeout() {
    let _watchdog = Watchdog::new();

    create_test_directory();
    let socket_name = generate_file_path();
    let handle = BarrierHandle::new();
    let handle_2 = BarrierHandle::new();
    let barrier = BarrierBuilder::new(2).create(&handle).unwrap();
    let barrier_2 = BarrierBuilder::new(2).create(&handle_2).unwrap();

    let mut start = Time::default();
    thread_scope(|s| {
        s.thread_builder()
            .spawn(|| {
                let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
                    .permission(Permission::OWNER_READ_WRITE)
                    .creation_mode(CreationMode::PurgeAndCreate)
                    .create()
                    .unwrap();
                barrier.wait();
                barrier_2.wait();

                let mut receive_data: Vec<u8> = vec![0, 0, 0, 0, 0, 0];
                sut_receiver
                    .timed_receive(receive_data.as_mut_slice(), TIMEOUT)
                    .ok();
            })
            .expect("failed to spawn thread");

        barrier.wait();
        start = Time::now().expect("failed to acquire time");
        barrier_2.wait();

        Ok(())
    })
    .expect("failed to spawn thread");

    assert_that!(start.elapsed().expect("failed to get elapsed time"), time_at_least TIMEOUT);
}

#[test]
pub fn sending_receiving_with_single_fd_works() {
    test_requires!(POSIX_SUPPORT_UNIX_DATAGRAM_SOCKETS_ANCILLARY_DATA);

    let mut test = TestFixture::new();

    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    let mut file_send_content = "itsy bitsy teeny schlurp".to_string();
    let file_sender = test.create_file_with_content(&mut file_send_content);
    let mut buffer = SocketAncillaryBuffer::new();
    let mut msg = SocketAncillary::new(&mut buffer);
    assert_that!(msg.add_fd(file_sender.file_descriptor().clone()), eq true);

    sut_sender.try_send_msg(&mut msg).unwrap();

    let mut buffer = SocketAncillaryBuffer::new();
    let mut received_msg = SocketAncillary::new(&mut buffer);
    sut_receiver.try_receive_msg(&mut received_msg).unwrap();
    let mut fd_vec = received_msg.extract_fds();
    assert_that!(fd_vec, len 1);

    let mut file_receiver = File::from_file_descriptor(fd_vec.remove(0), AccessMode::ReadWrite);

    // since FDs are showing to the same in kernel representation, the file offset
    // needs to be reset to zero to read the content from the start
    file_receiver.seek(0).unwrap();
    let mut file_recv_content = String::new();
    let bytes_read = file_receiver
        .read_to_string(&mut file_recv_content)
        .unwrap();

    assert_that!(bytes_read, eq file_send_content.len() as u64);
    assert_that!(file_recv_content, eq file_send_content);

    file_recv_content = "back to base".to_string();

    file_receiver.truncate(0).unwrap();
    file_receiver.seek(0).unwrap();

    file_receiver
        .write(unsafe { file_recv_content.as_mut_vec() }.as_slice())
        .unwrap();

    file_sender.seek(0).unwrap();
    file_send_content.clear();
    let bytes_read = file_sender.read_to_string(&mut file_send_content).unwrap();

    assert_that!(bytes_read, eq file_recv_content.len() as u64);
    assert_that!(file_recv_content, eq file_send_content);
}

#[test]
pub fn sending_receiving_credentials_works() {
    test_requires!(POSIX_SUPPORT_UNIX_DATAGRAM_SOCKETS_ANCILLARY_DATA);

    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    let send_credentials = SocketCred::new();

    let mut buffer = SocketAncillaryBuffer::new();
    let mut msg = SocketAncillary::new(&mut buffer);
    msg.set_creds(&send_credentials);

    sut_sender.try_send_msg(&mut msg).unwrap();

    let mut buffer = SocketAncillaryBuffer::new();
    let mut received_msg = SocketAncillary::new(&mut buffer);
    sut_receiver.try_receive_msg(&mut received_msg).unwrap();
    let recv_credentials = received_msg.get_creds();
    assert_that!(recv_credentials, eq Some(send_credentials));
}

#[test]
pub fn sending_receiving_with_max_supported_fd_and_credentials_works() {
    test_requires!(POSIX_SUPPORT_UNIX_DATAGRAM_SOCKETS_ANCILLARY_DATA);

    let mut test = TestFixture::new();

    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    const NUMBER_OF_FILES: usize = MAX_FILE_DESCRIPTORS_PER_MESSAGE;
    let mut file_send_content: Vec<String> = vec![];
    let mut file_sender: Vec<File> = vec![];
    let mut buffer = SocketAncillaryBuffer::new();
    let mut msg = SocketAncillary::new(&mut buffer);

    for i in 0..NUMBER_OF_FILES {
        file_send_content.push(i.to_string() + "bla blubb fuu");
        file_sender.push(test.create_file_with_content(&mut file_send_content[i]));
        assert_that!(msg.add_fd(file_sender[i].file_descriptor().clone()), eq true);
    }

    let send_credentials = SocketCred::new();
    msg.set_creds(&send_credentials);

    sut_sender.try_send_msg(&mut msg).unwrap();

    let mut buffer = SocketAncillaryBuffer::new();
    let mut received_msg = SocketAncillary::new(&mut buffer);
    sut_receiver.try_receive_msg(&mut received_msg).unwrap();

    let recv_credentials = received_msg.get_creds();
    assert_that!(recv_credentials, eq Some(send_credentials));

    let mut fd_vec = received_msg.extract_fds();
    assert_that!(fd_vec, len NUMBER_OF_FILES);

    for send_content in file_send_content.iter().take(NUMBER_OF_FILES) {
        let file_receiver = File::from_file_descriptor(fd_vec.remove(0), AccessMode::ReadWrite);
        // since FDs are showing to the same in kernel representation, the file offset
        // needs to be reset to zero to read the content from the start
        file_receiver.seek(0).unwrap();
        let mut file_recv_content = String::new();
        file_receiver
            .read_to_string(&mut file_recv_content)
            .unwrap();

        assert_that!(file_recv_content, eq(*send_content));
    }
}

#[test]
pub fn abandoning_receiver_leaves_the_socket_but_closes_the_file_descriptor() {
    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let fd = unsafe { sut_receiver.file_descriptor().native_handle() };

    UnixDatagramReceiver::abandon(sut_receiver);

    let close_result = unsafe { posix::close(fd) };
    let errno = Errno::get();

    assert_that!(UnixDatagramReceiver::does_exist(&socket_name).unwrap(), eq true);
    assert_that!(close_result, eq - 1);
    assert_that!(errno, eq Errno::EBADF);

    File::remove(&socket_name).unwrap();
}

#[test]
pub fn abandoning_sender_closes_file_descriptor_and_socket_is_still_cleaned_up_from_receiver() {
    create_test_directory();
    let socket_name = generate_file_path();
    let sut_receiver = UnixDatagramReceiverBuilder::new(&socket_name)
        .permission(Permission::OWNER_READ_WRITE)
        .creation_mode(CreationMode::PurgeAndCreate)
        .create()
        .unwrap();

    let sut_sender = UnixDatagramSenderBuilder::new(&socket_name)
        .create()
        .unwrap();

    let fd = unsafe { sut_sender.file_descriptor().native_handle() };

    UnixDatagramSender::abandon(sut_sender);

    let close_result = unsafe { posix::close(fd) };
    let errno = Errno::get();

    assert_that!(UnixDatagramReceiver::does_exist(&socket_name).unwrap(), eq true);
    assert_that!(close_result, eq - 1);
    assert_that!(errno, eq Errno::EBADF);

    drop(sut_receiver);

    assert_that!(File::does_exist(&socket_name).unwrap(), eq false);
}

fn read_umask() -> posix::mode_t {
    unsafe {
        let previous = posix::umask(0o022);
        posix::umask(previous);
        previous
    }
}

#[test]
pub fn concurrent_bind_does_not_change_the_process_umask() {
    let _watchdog = Watchdog::new();

    create_test_directory();

    let before = read_umask();

    const CONCURRENT_BINDS: usize = 8;
    let paths: Vec<FilePath> = (0..CONCURRENT_BINDS)
        .map(|_| generate_file_path())
        .collect();

    let handle = BarrierHandle::new();
    let barrier = BarrierBuilder::new(CONCURRENT_BINDS as u32)
        .create(&handle)
        .unwrap();

    let successful_binds = AtomicUsize::new(0);

    thread_scope(|scope| {
        for path in &paths {
            scope
                .thread_builder()
                .spawn(|| {
                    barrier.wait();
                    let receiver = UnixDatagramReceiverBuilder::new(path)
                        .permission(Permission::OWNER_READ_WRITE)
                        .creation_mode(CreationMode::PurgeAndCreate)
                        .create();
                    assert_that!(receiver, is_ok);
                    successful_binds.fetch_add(1, Ordering::Relaxed);
                })
                .unwrap();
        }
        Ok(())
    })
    .unwrap();

    assert_that!(successful_binds.load(Ordering::Relaxed), eq CONCURRENT_BINDS);

    let after = read_umask();

    assert_that!(after, eq before);
}
