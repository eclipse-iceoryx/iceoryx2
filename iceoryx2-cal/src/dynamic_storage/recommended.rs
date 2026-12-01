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

/// Provides the recommended inter-process
/// [`DynamicStorage`](crate::dynamic_storage::DynamicStorage) concept
/// implementation for the target.
pub type Ipc<T> = crate::dynamic_storage::posix_shared_memory::Storage<T>;

/// Provides the recommended persistent inter-process
/// [`DynamicStorage`](crate::dynamic_storage::DynamicStorage) concept
/// implementation for the target.
#[cfg(not(target_os = "windows"))]
pub type PersistentIpc<T> = crate::dynamic_storage::posix_shared_memory::Storage<T>;
#[cfg(target_os = "windows")]
pub type PersistentIpc<T> = crate::dynamic_storage::file::Storage<T>;

/// Provides the recommended process-local
/// [`DynamicStorage`](crate::dynamic_storage::DynamicStorage) concept
/// implementation for the target.
pub type Local<T> = crate::dynamic_storage::process_local::Storage<T>;

/// Provides the recommended persistent process-local
/// [`DynamicStorage`](crate::dynamic_storage::DynamicStorage) concept
/// implementation for the target.
pub type PersistentLocal<T> = crate::dynamic_storage::process_local::Storage<T>;

/// Provides the recommended inter-process
/// [`DynamicStorageFamily`](crate::dynamic_storage::DynamicStorageFamily)
/// implementation for the target.
pub type IpcDynamicStorageFamily =
    crate::dynamic_storage::posix_shared_memory::PosixShmDynamicStorageFamily;

/// Provides the recommended persistent inter-process
/// [`DynamicStorageFamily`](crate::dynamic_storage::DynamicStorageFamily)
/// implementation for the target.
#[cfg(not(target_os = "windows"))]
pub type PersistentIpcDynamicStorageFamily =
    crate::dynamic_storage::posix_shared_memory::PosixShmDynamicStorageFamily;
#[cfg(target_os = "windows")]
pub type PersistentIpcDynamicStorageFamily = crate::dynamic_storage::file::FileDynamicStorageFamily;

/// Provides the recommended process-local
/// [`DynamicStorageFamily`](crate::dynamic_storage::DynamicStorageFamily)
/// implementation for the target.
pub type LocalDynamicStorageFamily =
    crate::dynamic_storage::process_local::ProcessLocalDynamicStorageFamily;

/// Provides the recommended persistent process-local
/// [`DynamicStorageFamily`](crate::dynamic_storage::DynamicStorageFamily)
/// implementation for the target.
pub type PersistentLocalDynamicStorageFamily =
    crate::dynamic_storage::process_local::ProcessLocalDynamicStorageFamily;
