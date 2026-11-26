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

mod compiler;
mod introspection;
mod pairing;
mod resolve;
mod schema;

use iceoryx2_bb_flatbuffers::reflection::root_as_schema;
use iceoryx2_integrations_ros2_link_adapter::typesupport::{IntrospectionKind, TypeSupport};
use iceoryx2_link_backend::service_description::Schema;
use iceoryx2_log::{fail, origin};

use super::flatbuffer::TablePlacement;
use super::overlay::Overlays;
use compiler::Compiler;

pub use compiler::Compiled;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    /// The path of the member from the message e.g. `header.stamp.sec`.
    pub path: String,
    pub refusal: Refusal,
}

impl core::fmt::Display for CompileError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}: {:?}", self.path, self.refusal)
    }
}

impl core::error::Error for CompileError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    MissingField,
    /// An overlay names a member that the message does not hold.
    UnknownMember,
    /// An overlay scales a member that is not an integer.
    UnscalableMember,
    /// An overlay gives a constant that its member or field cannot hold.
    ConstantMismatch,
    /// An overlay has a constant for a field of a struct.
    ConstantInStruct,
    Mismatch {
        member: String,
        field: String,
    },
    Unsupported {
        member: String,
    },
}

/// Compiles a model for the message that `schema` and `typesupport` both
/// describe and the layouts for both formats.
///
/// Fails when the two do not describe the same message.
pub fn compile(
    schema: &Schema,
    typesupport: &TypeSupport<IntrospectionKind>,
    overlays: &Overlays,
) -> Result<Compiled, CompileError> {
    const ROOT_MESSAGE_PATH: &str = "";

    let origin = origin!("compile");

    // Find the root table of the schema.
    let schema = root_as_schema(schema.bytes()).expect("a schema holds a binary flatbuffer schema");
    let root = schema.root_table().expect("a schema declares a root type");

    // Walk the message and the root table together.
    let mut compiler = Compiler {
        schema,
        overlays,
        compiled: Compiled::default(),
    };

    // SAFETY: the typesupport keeps the members valid while it is loaded.
    if let Err(error) = unsafe {
        compiler.compile_table(
            root,
            typesupport.members(),
            TablePlacement::Root,
            ROOT_MESSAGE_PATH,
        )
    } {
        fail!(
            from origin,
            with error,
            "Member '{}' has no value in '{}'", error.path, root.name()
        );
    }

    Ok(compiler.compiled)
}

fn join_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}.{name}")
    }
}
