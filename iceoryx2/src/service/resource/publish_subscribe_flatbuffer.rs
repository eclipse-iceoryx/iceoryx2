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

use super::{PAYLOAD_TYPE_DEFINITION, PublishSubscribeResourceConfig};
use crate::config::Config;
use crate::service;
use crate::service::builder::{ServiceCreateError, ServiceOpenError};
use crate::service::resource::RemoveStaleResourcesError;
use crate::service::resource::type_definition::TypeDefinitionStorage;
use crate::service::static_config::StaticConfig;
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_system_types::path::Path;
use iceoryx2_cal::static_storage::StaticStorage;
use iceoryx2_log::fail;

/// Bundles the type definition storage that backs a publish-subscribe resource when the
/// `flatbuffers` feature is enabled.
#[derive(Debug)]
pub(super) struct FlatbufferState<ServiceType: service::Service> {
    pub(super) storage: Option<ServiceType::StaticStorage>,
}

impl<ServiceType: service::Service> FlatbufferState<ServiceType> {
    pub(super) fn type_definition(&self) -> Option<&ServiceType::StaticStorage> {
        self.storage.as_ref()
    }

    pub(super) fn abandon_in_place(&mut self) {
        if let Some(td) = self.storage.as_mut() {
            unsafe {
                ServiceType::StaticStorage::abandon_in_place(core::ptr::NonNull::from_mut(td))
            };
        }
    }

    pub(super) fn drop_storage(&mut self) {
        drop(self.storage.take());
    }

    pub(super) fn acquire_ownership(&self) {
        if let Some(s) = &self.storage {
            s.acquire_ownership();
        }
    }
}

/// Creates the type definition storage and returns the resulting state together with the resource
/// path hint that shall be stored in the resource.
pub(super) fn create<ServiceType: service::Service>(
    resource_config: &PublishSubscribeResourceConfig<ServiceType>,
    static_config: &StaticConfig,
) -> Result<(FlatbufferState<ServiceType>, Option<Path>), ServiceCreateError> {
    match TypeDefinitionStorage::<ServiceType>::create(
        resource_config.type_definition.as_ref(),
        &PAYLOAD_TYPE_DEFINITION,
        resource_config.shared_node.config(),
        static_config,
    ) {
        Ok(Some(v)) => Ok((
            FlatbufferState {
                storage: Some(v.storage),
            },
            Some(v.path_hint),
        )),
        Ok(None) => Ok((FlatbufferState { storage: None }, None)),
        Err(e) => {
            fail!(from "PublishSubscribeResources::create()",
                with e,
                "Unable to create publish subscribe resources since the type definition storage could not be created. [{e:?}]");
        }
    }
}

/// Opens and verifies the type definition storage and returns the resulting state together with the
/// resource path hint that shall be stored in the resource.
pub(super) fn open<ServiceType: service::Service>(
    resource_config: &PublishSubscribeResourceConfig<ServiceType>,
    static_config: &StaticConfig,
) -> Result<(FlatbufferState<ServiceType>, Option<Path>), ServiceOpenError> {
    match TypeDefinitionStorage::<ServiceType>::open_and_verify(
        resource_config.type_definition.as_ref(),
        &static_config
            .publish_subscribe()
            .message_type_details()
            .payload,
        &PAYLOAD_TYPE_DEFINITION,
        resource_config.shared_node.config(),
        static_config,
        resource_config.flatbuffer_schema_compatibility_check,
    ) {
        Ok(Some(v)) => Ok((
            FlatbufferState {
                storage: Some(v.storage),
            },
            Some(v.path_hint),
        )),
        Ok(None) => Ok((FlatbufferState { storage: None }, None)),
        Err(e) => {
            fail!(from "PublishSubscribeResources::open()",
                 with e,
                 "Unable to open publish subscribe resources since the type definition storage could not be opened. [{e:?}]");
        }
    }
}

pub(super) fn remove_stale_resources<ServiceType: service::Service>(
    config: &Config,
    static_config: &StaticConfig,
) -> Result<(), RemoveStaleResourcesError> {
    let origin = "PublishSubscribeResources::remove_stale_resources()";
    let msg = "Failed to remove the stale publish subscribe resources";
    if let Err(e) = TypeDefinitionStorage::<ServiceType>::remove_stale(
        &PAYLOAD_TYPE_DEFINITION,
        config,
        static_config,
    ) {
        fail!(from origin,
            with e,
            "{msg} since the type definition storage could not be removed. [{e:?}]");
    }

    if let Err(e) =
        TypeDefinitionStorage::<ServiceType>::remove_resource_directory(config, static_config)
    {
        fail!(from origin,
            with e,
            "{msg} since the resource directory could not be removed. [{e:?}]");
    }

    Ok(())
}
