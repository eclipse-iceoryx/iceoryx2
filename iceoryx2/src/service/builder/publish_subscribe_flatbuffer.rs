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

use super::Builder;
use crate::config::Config;
use crate::service;
use crate::service::marker::{CustomPayloadMarker, Flatbuffer};
use crate::service::resource::flatbuffer_schema_source::{
    FlatbufferSchemaCompatibilityCheck, FlatbufferSchemaSource,
};
use crate::service::resource::type_definition::TypeDefinition;
use crate::service::resource::type_definition_error::ResolveTypeDefinitionError;
use crate::service::static_config::message_type_details::MessageTypeDetails;
use core::fmt::Debug;
use iceoryx2_bb_elementary_traits::iceoryx_send::IceoryxSend;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_bb_flatbuffers::TypeName;
use iceoryx2_bb_system_types::file_path::FilePath;
use iceoryx2_log::fail;

/// Bundles all FlatBuffers related state of the publish-subscribe [`Builder`].
#[derive(Debug, Clone)]
pub(super) struct FlatbufferState {
    pub(super) schema_source: FlatbufferSchemaSource,
    pub(super) schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
    pub(super) type_definition: Option<TypeDefinition>,
}

impl FlatbufferState {
    pub(super) fn new<Payload: Debug + IceoryxSend + ?Sized>() -> Self {
        Self {
            schema_source: FlatbufferSchemaSource::Lookup(TypeName::new::<Payload>()),
            schema_compatibility_check: FlatbufferSchemaCompatibilityCheck::Exact,
            type_definition: None,
        }
    }

    /// Resolves the payload schema into a type definition and stores the root type name in the
    /// message type details.
    pub(super) fn prepare_message_type_details(
        &mut self,
        message_type_details: &mut MessageTypeDetails,
        node_config: &Config,
        origin: &str,
    ) -> Result<(), ResolveTypeDefinitionError> {
        self.type_definition = fail!(from origin,
            when self.schema_source.try_create_type_definition(&message_type_details.payload, node_config),
            to ResolveTypeDefinitionError,
            "Unable to record the message type details since the schema of the payload could not be loaded.");
        // The bindings state `iox2::Flatbuffer` through the override since their
        // payload type carries no name. The root type is read from the schema and
        // added here.
        if let Some(type_definition) = &self.type_definition {
            message_type_details.payload.type_name = type_definition.type_name;
        }

        Ok(())
    }
}

impl<UserHeader: Debug + ZeroCopySend, ServiceType: service::Service>
    Builder<[CustomPayloadMarker], UserHeader, ServiceType>
{
    #[doc(hidden)]
    pub fn __internal_type_definition_name_hint(mut self, value: &TypeName) -> Self {
        if let FlatbufferSchemaSource::Lookup(type_name) = &mut self.flatbuffer.schema_source {
            *type_name = *value;
        }
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_flatbuffer_schema_path(mut self, path: &FilePath) -> Self {
        self.flatbuffer.schema_source = FlatbufferSchemaSource::File(*path);
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_flatbuffer_schema(mut self, schema: &[u8]) -> Self {
        self.flatbuffer.schema_source = FlatbufferSchemaSource::Bytes(schema.into());
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_flatbuffer_schema_compatibility_check(
        mut self,
        compatibility_check: FlatbufferSchemaCompatibilityCheck,
    ) -> Self {
        self.flatbuffer.schema_compatibility_check = compatibility_check;
        self
    }
}

impl<Payload: Debug, UserHeader: Debug + ZeroCopySend, ServiceType: service::Service>
    Builder<Flatbuffer<Payload>, UserHeader, ServiceType>
{
    /// Sets the path to the flatbuffer schema file. If this is not explicitly defined, iceoryx2
    /// will try to find the best fitting schema file in the configured flatbuffer schema paths
    /// defined in the config.
    pub fn flatbuffer_schema_path(mut self, path: &FilePath) -> Self {
        self.flatbuffer.schema_source = FlatbufferSchemaSource::File(*path);
        self
    }

    /// Sets the type of the flatbuffer schema compatibility check
    ///
    /// # SAFETY
    ///
    /// Setting the check to a value other than `Exact` requires the user to ensure that
    /// the Flatbuffer schema is compatible with the one used to create the service
    pub unsafe fn flatbuffer_schema_compatibility_check(
        mut self,
        compatibility_check: FlatbufferSchemaCompatibilityCheck,
    ) -> Self {
        self.flatbuffer.schema_compatibility_check = compatibility_check;
        self
    }
}
