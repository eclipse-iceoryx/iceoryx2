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

//! Errors describing why the type definition of a FlatBuffer payload could
//! not be resolved.
//!
//! The error types are kept independent of the FlatBuffers support so that the
//! builder APIs keep a stable signature even when the `flatbuffers` feature is
//! disabled. In that case the schema resolution code is not compiled and the
//! errors can never be produced.

use crate::service::builder::{ServiceCreateError, ServiceOpenError};

/// Why a schema file could not be located or read.
#[derive(Debug)]
// The variants are only constructed while the `flatbuffers` feature is
// enabled. The enums stay available unconditionally so that the builder
// signatures do not depend on the feature flag.
#[cfg_attr(not(feature = "flatbuffers"), allow(dead_code))]
pub(crate) enum SchemaPathError {
    /// No lookup path for FlatBuffer schema files is configured.
    NoFlatbufferSchemaSearchPathConfigured,
    /// No schema file fitting the type name was found.
    NoFittingSchemaFileFound,
    /// The schema file could not be read due to insufficient permissions.
    InsufficientPermissions,
    /// The operation was interrupted by a signal.
    Interrupt,
    /// An internal error occurred.
    InternalError,
}

impl From<SchemaPathError> for ServiceCreateError {
    fn from(value: SchemaPathError) -> Self {
        match value {
            SchemaPathError::InternalError => ServiceCreateError::InternalFailure,
            SchemaPathError::InsufficientPermissions => ServiceCreateError::InsufficientPermissions,
            SchemaPathError::NoFittingSchemaFileFound
            | SchemaPathError::NoFlatbufferSchemaSearchPathConfigured => {
                ServiceCreateError::UnableToAcquireTypeDefinition
            }
            SchemaPathError::Interrupt => ServiceCreateError::Interrupt,
        }
    }
}

impl From<SchemaPathError> for ServiceOpenError {
    fn from(value: SchemaPathError) -> Self {
        match value {
            SchemaPathError::InternalError => ServiceOpenError::InternalFailure,
            SchemaPathError::InsufficientPermissions => ServiceOpenError::InsufficientPermissions,
            SchemaPathError::NoFittingSchemaFileFound
            | SchemaPathError::NoFlatbufferSchemaSearchPathConfigured => {
                ServiceOpenError::UnableToAcquireTypeDefinition
            }
            SchemaPathError::Interrupt => ServiceOpenError::Interrupt,
        }
    }
}

/// Why a FlatBuffer type definition could not be resolved.
#[derive(Debug)]
#[cfg_attr(not(feature = "flatbuffers"), allow(dead_code))]
pub(crate) enum ResolveTypeDefinitionError {
    /// The schema could not be found or read.
    Schema(SchemaPathError),
    /// The schema is not a binary FlatBuffer schema.
    NotABinarySchema,
    /// The schema declares no `root_type`.
    NoRootType,
    /// The type name composed from the root type does not fit.
    TypeNameTooLong,
    /// The payload type name carries another root type than the schema.
    RootTypeMismatch,
}

impl From<SchemaPathError> for ResolveTypeDefinitionError {
    fn from(error: SchemaPathError) -> Self {
        Self::Schema(error)
    }
}
