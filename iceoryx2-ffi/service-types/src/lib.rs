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

#![no_std]

#[cfg(not(iceoryx2_customization_ffi_service_types))]
mod iceoryx2_ffi_service_types_recommended {
    pub type IpcService = iceoryx2::service::ipc_threadsafe::Service;
    pub type LocalService = iceoryx2::service::local_threadsafe::Service;

    pub const BUILTIN_SERVICE_TYPES: bool = true;
}
#[cfg(not(iceoryx2_customization_ffi_service_types))]
pub use iceoryx2_ffi_service_types_recommended::*;

#[cfg(iceoryx2_customization_ffi_service_types)]
pub use iceoryx2_customization_ffi_service_types::*;

#[cfg(iceoryx2_customization_ffi_service_types)]
pub const BUILTIN_SERVICE_TYPES: bool = false;
