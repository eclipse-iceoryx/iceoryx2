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

extern crate alloc;

use crate::config::internal;
use crate::{config::Config, service::Service};
use alloc::format;
use core::mem::MaybeUninit;

use iceoryx2_bb_concurrency::atomic::{AtomicU32, Ordering};
use iceoryx2_bb_container::semantic_string::SemanticString;
use iceoryx2_bb_derive_macros::ZeroCopySend;
use iceoryx2_bb_elementary::package_version::PackageVersion;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_bb_system_types::file_name::FileName;
use iceoryx2_cal::dynamic_storage::*;
use iceoryx2_cal::named_concept::*;
use iceoryx2_log::fail;
use iceoryx2_log::fatal_panic;

const GLOBAL_MGMT_NAME: FileName = unsafe { FileName::new_unchecked_const(b"node") };

#[derive(Debug, Default, ZeroCopySend)]
#[repr(C)]
struct State {
    node_counter: AtomicU32,
}

impl State {
    fn initialize(state: &mut MaybeUninit<Self>) {
        state.write(Self::default());
    }
}

#[derive(Debug)]
pub(crate) struct GlobalManagementSegment<S: Service> {
    storage: S::PersistentDynamicStorage<State>,
}

impl<S: Service> GlobalManagementSegment<S> {
    pub fn open_or_create(global_config: &Config) -> Result<Self, DynamicStorageOpenOrCreateError> {
        let origin = "GlobalManagementSegment::open_or_create()";
        let msg = "Unable to open or create the management segment";
        let config = Self::dynamic_storage_config(global_config);
        let storage = match <<S::PersistentDynamicStorage<State> as DynamicStorage<State>>::Builder<
            '_,
        > as NamedConceptBuilder<S::PersistentDynamicStorage<State>>>::new(
            &GLOBAL_MGMT_NAME
        )
        .has_ownership(false)
        .config(&config)
        .timeout(global_config.global.creation_timeout)
        .enable_global_access(true)
        .initializer(|state, _| {
            State::initialize(state);
            true
        })
        .open_or_create()
        {
            Ok(storage) => storage,
            Err(e) => {
                fail!(from origin, with e,
                    "{msg} since the underlying persistent dynamic storage could not be opened. [{e:?}]");
            }
        };

        Ok(Self { storage })
    }

    /// # Safety
    ///
    /// * It must be ensured that !NO! other process is running currently using the
    ///   same iceoryx2 domain.
    ///
    pub(crate) unsafe fn remove(global_config: &Config) -> Result<bool, NamedConceptRemoveError> {
        let origin = "GlobalManagementSegment::remove()";
        let msg = "Unable to remove the global management segment";
        let config = Self::dynamic_storage_config(global_config);
        match unsafe {
            <S::PersistentDynamicStorage<State> as NamedConceptMgmt>::remove_cfg(
                &GLOBAL_MGMT_NAME,
                &config,
            )
        } {
            Ok(v) => Ok(v),
            Err(e) => {
                fail!(from origin, with e, "{msg} due to {e:?}.");
            }
        }
    }

    pub fn increment_node_counter(&self) -> u32 {
        self.storage
            .get()
            .node_counter
            .fetch_add(1, Ordering::Relaxed)
    }

    fn dynamic_storage_config(
        global_config: &Config,
    ) -> <S::PersistentDynamicStorage<State> as NamedConceptMgmt>::Configuration {
        let mut suffix = internal::suffix::GLOBAL_MGMT;
        let ver = PackageVersion::get();
        fatal_panic!(
            from "dynamic_storage_config()",
            when suffix.insert_bytes(0, format!(".{}_{}_{}", ver.major(), ver.minor(), ver.patch()).as_bytes()),
            "This should never happen! Failed to added package version suffix to global management segment.");

        <S::PersistentDynamicStorage<State> as NamedConceptMgmt>::Configuration::default()
            .prefix(&global_config.global.prefix)
            .suffix(&suffix)
            .path_hint(global_config.global.root_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_sets_node_counter_to_zero_when_memory_contains_other_bytes() {
        let mut state = MaybeUninit::<State>::uninit();
        unsafe {
            state
                .as_mut_ptr()
                .cast::<u8>()
                .write_bytes(0xa5, core::mem::size_of::<State>())
        };

        State::initialize(&mut state);

        let state = unsafe { state.assume_init_ref() };
        assert_eq!(state.node_counter.load(Ordering::Relaxed), 0);
    }
}
