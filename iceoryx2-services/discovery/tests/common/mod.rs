// Copyright (c) 2025 Contributors to the Eclipse Foundation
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

use iceoryx2::config::Config;
use iceoryx2::service::service_hash::ServiceHash;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

fn static_config_path(config: &Config, hash: &ServiceHash) -> PathBuf {
    use iceoryx2::config::internal::{dirs, suffix};

    PathBuf::from(dirs::service_static_config_dir_hint(config).as_str()).join(format!(
        "{}{}{}",
        config.global.prefix,
        hash,
        suffix::SERVICE_STATIC_CONFIG_STORAGE
    ))
}

fn write_static_config(path: &Path, contents: &[u8]) {
    let original_permissions = fs::metadata(path)
        .expect("stat static config")
        .permissions();
    let mut writable_permissions = original_permissions.clone();
    writable_permissions.set_mode(original_permissions.mode() | 0o200);
    fs::set_permissions(path, writable_permissions).expect("make static config writable");
    let write_result = fs::write(path, contents);
    let restore_result = fs::set_permissions(path, original_permissions);
    restore_result.expect("restore static config permissions");
    write_result.expect("write static config");
}

pub(crate) struct CorruptedStaticConfig {
    path: PathBuf,
    original: Vec<u8>,
}

impl CorruptedStaticConfig {
    pub(crate) fn new(config: &Config, hash: &ServiceHash) -> Self {
        let path = static_config_path(config, hash);
        let original = fs::read(&path).expect("read static config");
        write_static_config(&path, b"invalid static service config");
        Self { path, original }
    }
}

impl Drop for CorruptedStaticConfig {
    fn drop(&mut self) {
        write_static_config(&self.path, &self.original);
    }
}
