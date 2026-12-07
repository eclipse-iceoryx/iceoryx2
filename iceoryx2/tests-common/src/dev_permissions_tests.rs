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

use core::time::Duration;

use iceoryx2::config::Config;
use iceoryx2::node::{NodeBuilder, NodeCreationFailure};
use iceoryx2::service::builder::publish_subscribe::PublishSubscribeCreateError;
use iceoryx2::service::ipc;
use iceoryx2::testing::*;
use iceoryx2_bb_posix::directory::Directory;
use iceoryx2_bb_posix::file::Permission;
use iceoryx2_bb_posix::file_descriptor::FileDescriptorManagement;
use iceoryx2_bb_posix::testing::generate_file_path;
use iceoryx2_bb_posix::user::User;
use iceoryx2_bb_system_types::path::Path;
use iceoryx2_bb_testing::assert_that;
use iceoryx2_bb_testing_macros::test;

fn is_root() -> bool {
    User::from_self().unwrap().uid().value() == 0
}

fn generate_config_with_own_root() -> Config {
    let mut config = generate_isolated_config();
    config.global.creation_timeout = Duration::ZERO;
    let root = generate_file_path().into();
    Directory::create(&root, Permission::OWNER_ALL).unwrap();
    config.global.set_root_path(&root);
    config
}

fn create_read_only_directory(path: &Path) -> Directory {
    let mut directory = Directory::create(path, Permission::OWNER_ALL).unwrap();
    directory
        .set_permission(Permission::OWNER_READ_EXEC)
        .unwrap();
    directory
}

#[test]
fn node_creation_fails_with_insufficient_permissions_when_node_directory_is_read_only() {
    if is_root() {
        return;
    }

    let config = generate_config_with_own_root();
    let mut node_directory = create_read_only_directory(&config.global.node_dir());

    let result = NodeBuilder::new().config(&config).create::<ipc::Service>();

    node_directory
        .set_permission(Permission::OWNER_ALL)
        .unwrap();
    Directory::remove(config.global.root_path()).unwrap();

    assert_that!(result, is_err);
    assert_that!(result.err().unwrap(), eq NodeCreationFailure::InsufficientPermissions);
}

#[test]
fn service_creation_fails_when_service_directory_is_read_only() {
    if is_root() {
        return;
    }

    let config = generate_config_with_own_root();
    let node = NodeBuilder::new()
        .config(&config)
        .create::<ipc::Service>()
        .unwrap();
    let mut service_directory = create_read_only_directory(&config.global.service_dir());

    let result = node
        .service_builder(&generate_service_name())
        .publish_subscribe::<u64>()
        .create();

    service_directory
        .set_permission(Permission::OWNER_ALL)
        .unwrap();
    drop(node);
    Directory::remove(config.global.root_path()).unwrap();

    assert_that!(result, is_err);
    assert_that!(result.err().unwrap(), eq PublishSubscribeCreateError::IsBeingCreatedByAnotherInstance);
}
