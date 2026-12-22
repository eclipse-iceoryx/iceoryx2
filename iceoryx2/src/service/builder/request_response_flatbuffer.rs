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
use crate::service::Service;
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

/// Bundles all FlatBuffers related state of the request-response [`Builder`].
#[derive(Debug, Clone)]
pub(super) struct FlatbufferState {
    pub(super) request_schema_source: FlatbufferSchemaSource,
    pub(super) response_schema_source: FlatbufferSchemaSource,
    pub(super) request_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
    pub(super) response_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
    pub(super) request_type_definition: Option<TypeDefinition>,
    pub(super) response_type_definition: Option<TypeDefinition>,
}

impl FlatbufferState {
    pub(super) fn new<
        RequestPayload: Debug + IceoryxSend + ?Sized,
        ResponsePayload: Debug + IceoryxSend + ?Sized,
    >() -> Self {
        Self {
            request_schema_source: FlatbufferSchemaSource::Lookup(TypeName::new::<RequestPayload>()),
            response_schema_source: FlatbufferSchemaSource::Lookup(
                TypeName::new::<ResponsePayload>(),
            ),
            request_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck::Exact,
            response_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck::Exact,
            request_type_definition: None,
            response_type_definition: None,
        }
    }

    /// Resolves the request and response schemas into type definitions and stores the root type
    /// names in the message type details.
    pub(super) fn prepare_message_type_details(
        &mut self,
        request_details: &mut MessageTypeDetails,
        response_details: &mut MessageTypeDetails,
        node_config: &Config,
        origin: &str,
    ) -> Result<(), ResolveTypeDefinitionError> {
        self.request_type_definition = fail!(from origin,
            when self.request_schema_source.try_create_type_definition(&request_details.payload, node_config),
            to ResolveTypeDefinitionError,
            "Unable to record the message type details since the schema of the request could not be loaded.");
        // The bindings state `iox2::Flatbuffer` through the override since their
        // payload type carries no name. The root type is read from the schema and
        // added here.
        if let Some(type_definition) = &self.request_type_definition {
            request_details.payload.type_name = type_definition.type_name;
        }

        self.response_type_definition = fail!(from origin,
            when self.response_schema_source.try_create_type_definition(&response_details.payload, node_config),
            to ResolveTypeDefinitionError,
            "Unable to record the message type details since the schema of the response could not be loaded.");
        // The bindings state `iox2::Flatbuffer` through the override since their
        // payload type carries no name. The root type is read from the schema and
        // added here.
        if let Some(type_definition) = &self.response_type_definition {
            response_details.payload.type_name = type_definition.type_name;
        }

        Ok(())
    }
}

impl<
    ServiceType: Service,
    RequestHeader: Debug + ZeroCopySend,
    ResponseHeader: Debug + ZeroCopySend,
>
    Builder<
        [CustomPayloadMarker],
        RequestHeader,
        [CustomPayloadMarker],
        ResponseHeader,
        ServiceType,
    >
{
    #[doc(hidden)]
    pub fn __internal_request_type_definition_name_hint(mut self, value: &TypeName) -> Self {
        if let FlatbufferSchemaSource::Lookup(type_name) =
            &mut self.flatbuffer.request_schema_source
        {
            *type_name = *value;
        }
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_request_flatbuffer_schema_path(mut self, path: &FilePath) -> Self {
        self.flatbuffer.request_schema_source = FlatbufferSchemaSource::File(*path);
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_request_flatbuffer_schema(mut self, schema: &[u8]) -> Self {
        self.flatbuffer.request_schema_source = FlatbufferSchemaSource::Bytes(schema.into());
        self
    }

    #[doc(hidden)]
    pub fn __internal_response_type_definition_name_hint(mut self, value: &TypeName) -> Self {
        if let FlatbufferSchemaSource::Lookup(type_name) =
            &mut self.flatbuffer.response_schema_source
        {
            *type_name = *value;
        }
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_response_flatbuffer_schema_path(mut self, path: &FilePath) -> Self {
        self.flatbuffer.response_schema_source = FlatbufferSchemaSource::File(*path);
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_response_flatbuffer_schema(mut self, schema: &[u8]) -> Self {
        self.flatbuffer.response_schema_source = FlatbufferSchemaSource::Bytes(schema.into());
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_request_flatbuffer_schema_compatibility_check(
        mut self,
        compatibility_check: FlatbufferSchemaCompatibilityCheck,
    ) -> Self {
        self.flatbuffer.request_schema_compatibility_check = compatibility_check;
        self
    }

    #[doc(hidden)]
    pub unsafe fn __internal_response_flatbuffer_schema_compatibility_check(
        mut self,
        compatibility_check: FlatbufferSchemaCompatibilityCheck,
    ) -> Self {
        self.flatbuffer.response_schema_compatibility_check = compatibility_check;
        self
    }
}

impl<
    RequestPayload: Debug,
    RequestHeader: Debug + ZeroCopySend,
    ResponsePayload: Debug + IceoryxSend + ?Sized,
    ResponseHeader: Debug + ZeroCopySend,
    ServiceType: Service,
> Builder<Flatbuffer<RequestPayload>, RequestHeader, ResponsePayload, ResponseHeader, ServiceType>
{
    /// Sets the path to the request type flatbuffer schema file. If this is not explicitly defined, iceoryx2
    /// will try to find the best fitting schema file in the configured flatbuffer schema paths
    /// defined in the config.
    pub fn request_flatbuffer_schema_path(mut self, path: &FilePath) -> Self {
        self.flatbuffer.request_schema_source = FlatbufferSchemaSource::File(*path);
        self
    }

    /// Sets the type of the flatbuffer schema compatibility check
    ///
    /// # SAFETY
    ///
    /// Setting the check to a value other than `Exact` requires the user to ensure that
    /// the Flatbuffer schema is compatible with the one used to create the service
    pub unsafe fn request_flatbuffer_schema_compatibility_check(
        mut self,
        compatibility_check: FlatbufferSchemaCompatibilityCheck,
    ) -> Self {
        self.flatbuffer.request_schema_compatibility_check = compatibility_check;
        self
    }
}

impl<
    RequestPayload: Debug + IceoryxSend + ?Sized,
    RequestHeader: Debug + ZeroCopySend,
    ResponsePayload: Debug,
    ResponseHeader: Debug + ZeroCopySend,
    ServiceType: Service,
> Builder<RequestPayload, RequestHeader, Flatbuffer<ResponsePayload>, ResponseHeader, ServiceType>
{
    /// Sets the path to the response type flatbuffer schema file. If this is not explicitly defined, iceoryx2
    /// will try to find the best fitting schema file in the configured flatbuffer schema paths
    /// defined in the config.
    pub fn response_flatbuffer_schema_path(mut self, path: &FilePath) -> Self {
        self.flatbuffer.response_schema_source = FlatbufferSchemaSource::File(*path);
        self
    }

    /// Sets the type of the flatbuffer schema compatibility check
    ///
    /// # SAFETY
    ///
    /// Setting the check to a value other than `Exact` requires the user to ensure that
    /// the Flatbuffer schema is compatible with the one used to create the service
    pub unsafe fn response_flatbuffer_schema_compatibility_check(
        mut self,
        compatibility_check: FlatbufferSchemaCompatibilityCheck,
    ) -> Self {
        self.flatbuffer.response_schema_compatibility_check = compatibility_check;
        self
    }
}
