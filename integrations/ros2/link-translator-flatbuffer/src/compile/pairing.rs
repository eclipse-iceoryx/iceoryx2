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
use iceoryx2_log::{fail, origin};
use r2r_rcl::{
    rosidl_typesupport_introspection_c__MessageMember as MessageMember,
    rosidl_typesupport_introspection_c__MessageMembers as MessageMembers,
};

use super::{CompileError, Refusal, introspection, join_path, schema};
use crate::model::ScalarType;
use crate::overlay::{Overlay, Value};

/// The members of a message or the fields of a flatbuffer table or a struct
/// paired with its counterpart or with a constant.
#[derive(Default)]
pub(super) struct Pairing<'a> {
    /// By order in the message. Fields without a member come last.
    pub(super) entries: Vec<PairingEntry<'a>>,
}

pub(super) enum PairingEntry<'a> {
    Pair(Pair<'a>),
    MemberConstant(MemberConstant<'a>),
    FieldConstant(FieldConstant<'a>),
}

/// A member of a message and the field it is paired with.
pub(super) struct Pair<'a> {
    pub(super) member_path: MemberPath<'a>,
    pub(super) field_path: FieldPath<'a>,
    pub(super) lossy: bool,
    pub(super) factor: Option<u32>,
}

/// The path to a member from a message.
pub(super) struct MemberPath<'a> {
    pub(super) member: &'a MessageMember,
    /// The path of the member from the root message e.g. `pose.orientation.w`.
    pub(super) path_from_root: String,
    /// The path of the member from the message of the overlay e.g.
    /// `orientation.w`.
    pub(super) path_from_message: String,
}

/// The path to a field from a table or a struct.
pub(super) struct FieldPath<'a> {
    /// The fields that the path passes, in the order of the path e.g. `a`
    /// then `b` for `a.b.c`. Empty when the path is a single name.
    pub(super) through: Vec<reflection::Field<'a>>,
    /// The field the path leads to e.g. `c` for `a.b.c`.
    pub(super) field: reflection::Field<'a>,
}

/// A member that has a constant and no field.
pub(super) struct MemberConstant<'a> {
    pub(super) member_path: MemberPath<'a>,
    pub(super) value: &'a Value,
}

/// A field that has a constant and no member.
pub(super) struct FieldConstant<'a> {
    pub(super) field: reflection::Field<'a>,
    pub(super) value: &'a Value,
}

impl<'a> Pairing<'a> {
    /// Pairs the members of `message` with the fields of the table or the
    /// struct `object`.
    ///
    /// Fails when the overlay does not fit the message or a member has no field.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    pub(super) unsafe fn of(
        schema: reflection::Schema<'a>,
        object: Object<'a>,
        message: *const MessageMembers,
        overlay: &'a Overlay,
        message_path: &str,
    ) -> Result<Self, CompileError> {
        let origin = origin!("compile::Pairing::of");

        // Check that the overlay fits the message and the object.
        unsafe { require_members(overlay, message, message_path)? };
        if object.is_struct()
            && let Some(name) = overlay.constant_fields().next()
        {
            fail!(
                from origin,
                with CompileError { path: join_path(message_path, name), refusal: Refusal::ConstantInStruct },
                "The field '{}' has a constant but it is a field of a struct", name
            );
        }

        let mut pairing = Self::default();
        unsafe { pairing.pair_members(schema, object, message, overlay, message_path, "")? };
        pairing.add_field_constants(object, overlay, message_path)?;

        Ok(pairing)
    }

    /// Pairs each member of `message` with a field or a constant.
    ///
    /// The members of a nested message that a path of `overlay` leads into
    /// are paired individually. The diagram shows the paired members for the
    /// path `header.stamp`.
    ///
    /// ```text
    /// header
    ///   stamp        ->    header.stamp
    ///   frame_id     ->    header.frame_id
    /// pose           ->    pose
    /// ```
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded,
    /// and every path of `overlay` must name a member of its message.
    unsafe fn pair_members(
        &mut self,
        schema: reflection::Schema<'a>,
        object: Object<'a>,
        message: *const MessageMembers,
        overlay: &'a Overlay,
        path_from_root: &str,
        path_from_message: &str,
    ) -> Result<(), CompileError> {
        for member in unsafe { introspection::members(message) } {
            let name = unsafe { introspection::member_name(member) };
            let member_path = MemberPath {
                member,
                path_from_root: join_path(path_from_root, name),
                path_from_message: join_path(path_from_message, name),
            };

            if overlay.has_path_through(&member_path.path_from_message) {
                let nested = unsafe { introspection::message(member) };
                unsafe {
                    self.pair_members(
                        schema,
                        object,
                        nested,
                        overlay,
                        &member_path.path_from_root,
                        &member_path.path_from_message,
                    )?
                };
            } else {
                let entry = unsafe { pair_member(schema, object, overlay, member_path)? };
                self.entries.push(entry);
            }
        }

        Ok(())
    }

    /// Adds the fields of `object` that have a constant and no member.
    fn add_field_constants(
        &mut self,
        object: Object<'a>,
        overlay: &'a Overlay,
        message_path: &str,
    ) -> Result<(), CompileError> {
        for name in overlay.constant_fields() {
            let value = overlay
                .field_constant(name)
                .expect("the overlay has a constant for the field");
            let field = schema::field(object, name).map_err(|refusal| CompileError {
                path: join_path(message_path, name),
                refusal,
            })?;
            self.entries
                .push(PairingEntry::FieldConstant(FieldConstant { field, value }));
        }

        Ok(())
    }
}

/// Pairs the member at `member_path` with a field or a constant.
///
/// # Safety
///
/// The introspection typesupport of the member must be loaded.
unsafe fn pair_member<'a>(
    schema: reflection::Schema<'a>,
    object: Object<'a>,
    overlay: &'a Overlay,
    member_path: MemberPath<'a>,
) -> Result<PairingEntry<'a>, CompileError> {
    let origin = origin!("compile::pair_member");

    let member = member_path.member;
    let path_from_message = &member_path.path_from_message;

    // A member with a constant has no field.
    if let Some(value) = overlay.member_constant(path_from_message) {
        return Ok(PairingEntry::MemberConstant(MemberConstant {
            member_path,
            value,
        }));
    }

    // Only an integer can have a factor.
    let factor = overlay.factor(path_from_message);
    if factor.is_some() {
        require_integer(member).map_err(|refusal| CompileError {
            path: member_path.path_from_root.clone(),
            refusal,
        })?;
    }

    // Find the path of the field the member is paired with.
    let name = unsafe { introspection::member_name(member) };
    let Some(field_path) = field_name(overlay, path_from_message, name) else {
        fail!(
            from origin,
            with CompileError { path: member_path.path_from_root, refusal: Refusal::MissingField },
            "Member '{}' sits below a path of its overlay and has no pair", name
        );
    };

    // A field with a constant has no member.
    if overlay.field_constant(field_path).is_some() {
        fail!(
            from origin,
            with CompileError { path: member_path.path_from_root, refusal: Refusal::MissingField },
            "Member '{}' has no pair since the field '{}' has a constant", name, field_path
        );
    }

    // Find the path to the field through nested tables and structs.
    let field_path = find_field(schema, object, field_path).map_err(|refusal| CompileError {
        path: member_path.path_from_root.clone(),
        refusal,
    })?;

    let lossy = overlay.lossy(path_from_message);
    Ok(PairingEntry::Pair(Pair {
        member_path,
        field_path,
        lossy,
        factor,
    }))
}

/// The name of the field that the member `name` pairs with.
///
/// Returns None for a member below a path of the overlay that has
/// no pair.
fn field_name<'a>(overlay: &'a Overlay, path_from_message: &str, name: &'a str) -> Option<&'a str> {
    match overlay.field(path_from_message) {
        Some(field) => Some(field),
        None if path_from_message == name => Some(name),
        None => None,
    }
}

/// Fails when `overlay` names a member that `message` does not hold.
///
/// # Safety
///
/// The introspection typesupport that `message` points into must be loaded.
unsafe fn require_members(
    overlay: &Overlay,
    message: *const MessageMembers,
    message_path: &str,
) -> Result<(), CompileError> {
    let origin = origin!("compile::require_members");

    for member in overlay.members() {
        if !unsafe { introspection::has_member(message, member) } {
            fail!(
                from origin,
                with CompileError { path: join_path(message_path, member), refusal: Refusal::UnknownMember },
                "The overlay names '{}' but the message has no such member", member
            );
        }
    }

    Ok(())
}

/// Fails when `member` is not a single integer.
fn require_integer(member: &MessageMember) -> Result<(), Refusal> {
    let origin = origin!("compile::require_integer");

    let is_integer =
        !member.is_array_ && introspection::scalar_type(member).is_some_and(ScalarType::is_integer);
    if !is_integer {
        fail!(
            from origin,
            with Refusal::UnscalableMember,
            "A {} member is not an integer and cannot be scaled", introspection::member_type(member)
        );
    }

    Ok(())
}

/// Finds the field at `path` below the table or the struct `object`.
///
/// Fails when the path does not lead to a field.
fn find_field<'a>(
    schema: reflection::Schema<'a>,
    object: Object<'a>,
    path: &str,
) -> Result<FieldPath<'a>, Refusal> {
    let origin = origin!("compile::find_field");

    let mut through = Vec::new();
    let mut object = object;
    let mut remaining = path;
    loop {
        let (name, below) = split_path(remaining);
        let field = schema::field(object, name)?;
        let Some(below) = below else {
            return Ok(FieldPath { through, field });
        };
        let Some(nested) = schema::object(schema, field) else {
            fail!(
                from origin,
                with Refusal::MissingField,
                "The path '{}' leads through '{}' which holds neither a table nor a struct", path, name
            );
        };
        through.push(field);
        object = nested;
        remaining = below;
    }
}

/// The first name of `path` and the path below it if there is one.
fn split_path(path: &str) -> (&str, Option<&str>) {
    match path.split_once('.') {
        Some((name, below)) => (name, Some(below)),
        None => (path, None),
    }
}
