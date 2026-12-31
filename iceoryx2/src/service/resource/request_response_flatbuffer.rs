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

use super::{REQUEST_TYPE_DEFINITION, RESPONSE_TYPE_DEFINITION, RequestResponseResourceConfig};
use crate::config::Config;
use crate::service;
use crate::service::builder::{ServiceCreateError, ServiceOpenError};
use crate::service::resource::RemoveStaleResourcesError;
use crate::service::resource::flatbuffer_schema_source::FlatbufferSchemaCompatibilityCheck;
use crate::service::resource::type_definition::{TypeDefinition, TypeDefinitionStorage};
use crate::service::static_config::StaticConfig;
use crate::service::static_config::message_type_details::TypeDetail;
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_system_types::file_name::FileName;
use iceoryx2_bb_system_types::path::Path;
use iceoryx2_cal::static_storage::StaticStorage;
use iceoryx2_log::fail;

/// Bundles the request and response type definition storages that back a request-response resource
/// when the `flatbuffers` feature is enabled.
#[derive(Debug)]
pub(super) struct FlatbufferState<ServiceType: service::Service> {
    pub(super) request_storage: Option<ServiceType::StaticStorage>,
    pub(super) response_storage: Option<ServiceType::StaticStorage>,
}

impl<ServiceType: service::Service> FlatbufferState<ServiceType> {
    pub(super) fn request_type_definition(&self) -> Option<&ServiceType::StaticStorage> {
        self.request_storage.as_ref()
    }

    pub(super) fn response_type_definition(&self) -> Option<&ServiceType::StaticStorage> {
        self.response_storage.as_ref()
    }

    pub(super) fn abandon_in_place(&mut self) {
        if let Some(td) = self.request_storage.as_mut() {
            unsafe {
                ServiceType::StaticStorage::abandon_in_place(core::ptr::NonNull::from_mut(td))
            };
        }

        if let Some(td) = self.response_storage.as_mut() {
            unsafe {
                ServiceType::StaticStorage::abandon_in_place(core::ptr::NonNull::from_mut(td))
            };
        }
    }

    pub(super) fn drop_storage(&mut self) {
        drop(self.request_storage.take());
        drop(self.response_storage.take());
    }

    pub(super) fn acquire_ownership(&self) {
        if let Some(s) = &self.request_storage {
            s.acquire_ownership();
        }

        if let Some(s) = &self.response_storage {
            s.acquire_ownership();
        }
    }
}

/// Creates the request and response type definition storages and returns the resulting state
/// together with the resource path hint that shall be stored in the resource.
pub(super) fn create<ServiceType: service::Service>(
    resource_config: &RequestResponseResourceConfig<ServiceType>,
    static_config: &StaticConfig,
) -> Result<(FlatbufferState<ServiceType>, Option<Path>), ServiceCreateError> {
    let request_storage = create_type_storage::<ServiceType>(
        resource_config.request_type_definition.as_ref(),
        &REQUEST_TYPE_DEFINITION,
        resource_config.shared_node.config(),
        static_config,
    )?;
    let response_storage = create_type_storage::<ServiceType>(
        resource_config.response_type_definition.as_ref(),
        &RESPONSE_TYPE_DEFINITION,
        resource_config.shared_node.config(),
        static_config,
    )?;

    let mut path_hint = request_storage.as_ref().map(|v| v.path_hint);
    if path_hint.is_none() {
        path_hint = response_storage.as_ref().map(|v| v.path_hint);
    }

    Ok((
        FlatbufferState {
            request_storage: request_storage.map(|v| v.storage),
            response_storage: response_storage.map(|v| v.storage),
        },
        path_hint,
    ))
}

/// Opens and verifies the request and response type definition storages and returns the resulting
/// state together with the resource path hint that shall be stored in the resource.
pub(super) fn open<ServiceType: service::Service>(
    resource_config: &RequestResponseResourceConfig<ServiceType>,
    static_config: &StaticConfig,
) -> Result<(FlatbufferState<ServiceType>, Option<Path>), ServiceOpenError> {
    let request_storage = open_type_storage::<ServiceType>(
        resource_config.request_type_definition.as_ref(),
        &static_config
            .request_response()
            .request_message_type_details()
            .payload,
        &REQUEST_TYPE_DEFINITION,
        resource_config.shared_node.config(),
        static_config,
        resource_config.request_flatbuffer_schema_compatibility_check,
    )?;
    let response_storage = open_type_storage::<ServiceType>(
        resource_config.response_type_definition.as_ref(),
        &static_config
            .request_response()
            .response_message_type_details()
            .payload,
        &RESPONSE_TYPE_DEFINITION,
        resource_config.shared_node.config(),
        static_config,
        resource_config.response_flatbuffer_schema_compatibility_check,
    )?;

    let mut path_hint = request_storage.as_ref().map(|v| v.path_hint);
    if path_hint.is_none() {
        path_hint = response_storage.as_ref().map(|v| v.path_hint);
    }

    Ok((
        FlatbufferState {
            request_storage: request_storage.map(|v| v.storage),
            response_storage: response_storage.map(|v| v.storage),
        },
        path_hint,
    ))
}

pub(super) fn remove_stale_resources<ServiceType: service::Service>(
    config: &Config,
    static_config: &StaticConfig,
) -> Result<(), RemoveStaleResourcesError> {
    let origin = "RequestResponseResources::remove_stale_resources()";
    let msg = "Failed to remove the stale request response resource";
    if let Err(e) = TypeDefinitionStorage::<ServiceType>::remove_stale(
        &REQUEST_TYPE_DEFINITION,
        config,
        static_config,
    ) {
        fail!(from origin,
            with e,
            "{msg} since the request type definition storage could not be removed. [{e:?}]");
    }

    if let Err(e) = TypeDefinitionStorage::<ServiceType>::remove_stale(
        &RESPONSE_TYPE_DEFINITION,
        config,
        static_config,
    ) {
        fail!(from origin,
            with e,
            "{msg} since the response type definition storage could not be removed. [{e:?}]");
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

fn create_type_storage<ServiceType: service::Service>(
    type_definition: Option<&TypeDefinition>,
    name: &FileName,
    config: &Config,
    static_config: &StaticConfig,
) -> Result<Option<TypeDefinitionStorage<ServiceType>>, ServiceCreateError> {
    match TypeDefinitionStorage::<ServiceType>::create(type_definition, name, config, static_config)
    {
        Ok(v) => Ok(v),
        Err(e) => {
            fail!(from "RequestResponseResources::create()",
                with e,
                "Unable to create request response resources since the type definition storage {name} could not be created. [{e:?}]");
        }
    }
}

fn open_type_storage<ServiceType: service::Service>(
    type_definition: Option<&TypeDefinition>,
    expected_payload: &TypeDetail,
    name: &FileName,
    config: &Config,
    static_config: &StaticConfig,
    flatbuffer_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
) -> Result<Option<TypeDefinitionStorage<ServiceType>>, ServiceOpenError> {
    match TypeDefinitionStorage::<ServiceType>::open_and_verify(
        type_definition,
        expected_payload,
        name,
        config,
        static_config,
        flatbuffer_schema_compatibility_check,
    ) {
        Ok(v) => Ok(v),
        Err(e) => {
            fail!(from "RequestResponseResources::open()",
                with e,
                "Unable to open request response resources since the type definition storage {name} could not be opened. [{e:?}]");
        }
    }
}
