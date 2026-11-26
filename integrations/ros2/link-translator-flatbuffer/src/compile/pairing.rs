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

use iceoryx2_bb_flatbuffers::reflection::{self, Object};
use r2r_rcl::{
    rosidl_typesupport_introspection_c__MessageMember as MessageMember,
    rosidl_typesupport_introspection_c__MessageMembers as MessageMembers,
};

use super::{CompileError, introspection, join_path, schema};
use crate::overlay::Overlay;

/// The pairs of the members of a message with the fields of a table or a
/// struct.
pub(super) struct Pairing<'a> {
    /// By order in the message.
    pub(super) entries: Vec<PairingEntry<'a>>,
}

pub(super) enum PairingEntry<'a> {
    Pair(Pair<'a>),
}

/// A member of a message and the field it is paired with.
pub(super) struct Pair<'a> {
    pub(super) member: &'a MessageMember,
    /// The path of the member from the root message.
    pub(super) member_path: String,
    pub(super) field: reflection::Field<'a>,
}

impl<'a> Pairing<'a> {
    /// Pairs the members of `message` with the fields of the table or the
    /// struct `object`.
    ///
    /// Fails when a member has no field.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    pub(super) unsafe fn of(
        object: Object<'a>,
        message: *const MessageMembers,
        overlay: &'a Overlay,
        message_path: &str,
    ) -> Result<Self, CompileError> {
        let mut entries = Vec::new();
        for member in unsafe { introspection::members(message) } {
            let name = unsafe { introspection::member_name(member) };
            let member_path = join_path(message_path, name);
            let field_name = overlay.field(name).unwrap_or(name);
            let field = schema::field(object, field_name).map_err(|refusal| CompileError {
                path: member_path.clone(),
                refusal,
            })?;
            entries.push(PairingEntry::Pair(Pair {
                member,
                member_path,
                field,
            }));
        }

        Ok(Self { entries })
    }
}
