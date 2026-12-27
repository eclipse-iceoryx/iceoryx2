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

use super::pairing::{FieldConstant, MemberConstant, MemberPath, Pair, Pairing, PairingEntry};
use super::resolve::Resolved;
use super::{CompileError, introspection, join_path, resolve, schema};
use crate::flatbuffer::{FieldPlacement, Slot, StructOffset, TableIndex, TablePlacement};
use crate::model::{Kind, Model, ModelIndex, ValueIndex};
use crate::overlay::{Overlay, Overlays};
use crate::{cdr, flatbuffer};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Compiled {
    pub model: Model,
    pub cdr: cdr::Layout,
    pub flatbuffer: flatbuffer::Layout,
}

impl Compiled {
    /// Adds a value of `kind` with its member and its field.
    ///
    /// Returns the index of the value.
    fn add_value(
        &mut self,
        kind: Kind,
        member_kind: cdr::MemberKind,
        placement: FieldPlacement,
        field_kind: flatbuffer::FieldKind,
    ) -> ValueIndex {
        // Add the value to the model.
        let index = ValueIndex(self.model.values.len() as u16);
        self.model.values.push(kind);

        // Add the member of the value to the CDR layout.
        self.cdr
            .members
            .push(cdr::MemberEntry { kind: member_kind });
        self.cdr.order.push(cdr::OrderEntry::Value(index));

        // Add the field of the value to the flatbuffer layout.
        self.flatbuffer.fields.push(flatbuffer::FieldEntry {
            placement,
            kind: field_kind,
        });

        index
    }

    /// Adds the compiled element of a sequence to the repeated models and
    /// layouts.
    ///
    /// Returns the index they share.
    fn add_repeated(&mut self, repeated: Compiled) -> ModelIndex {
        let index = ModelIndex(self.model.repeated.len() as u16);
        self.model.repeated.push(repeated.model);
        self.cdr.repeated.push(repeated.cdr);
        self.flatbuffer.repeated.push(repeated.flatbuffer);

        index
    }
}

pub(super) struct Compiler<'a> {
    pub(super) schema: reflection::Schema<'a>,
    pub(super) overlays: &'a Overlays,
    pub(super) compiled: Compiled,
}

impl<'a> Compiler<'a> {
    /// Compiles a message that a table holds.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    pub(super) unsafe fn compile_table(
        &mut self,
        object: Object<'a>,
        message: *const MessageMembers,
        placement: TablePlacement,
        message_path: &str,
    ) -> Result<(), CompileError> {
        let table = self.compiled.flatbuffer.add_table(placement);
        unsafe { self.compile_table_fields(object, table, message, message_path)? };
        self.compiled.flatbuffer.sort_struct_values();
        self.compiled.flatbuffer.update_plan();

        Ok(())
    }

    /// Compiles the fields of the table `object` with the members of a message.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    unsafe fn compile_table_fields(
        &mut self,
        object: Object<'a>,
        table: TableIndex,
        message: *const MessageMembers,
        message_path: &str,
    ) -> Result<(), CompileError> {
        let pairing = unsafe { self.pair_members_with_fields(object, message, message_path)? };
        for entry in pairing.entries {
            match entry {
                PairingEntry::Pair(pair) => match self.place_table_field(table, &pair) {
                    FieldPlacement::Table(slot) => unsafe { self.compile_table_field(pair, slot)? },
                    // A field path can lead into a struct. The struct holds
                    // the value at an offset.
                    placement @ (FieldPlacement::Struct { .. }
                    | FieldPlacement::VectorElement { .. }) => unsafe {
                        self.compile_struct_field(pair, placement)?
                    },
                },
                PairingEntry::MemberConstant(constant) => self.compile_member_constant(constant)?,
                PairingEntry::FieldConstant(constant) => {
                    self.compile_field_constant(table, constant, message_path)?
                }
            }
        }

        Ok(())
    }

    /// Compiles the member and the table field of `pair`.
    ///
    /// # Safety
    ///
    /// The introspection typesupport of the member of `pair` must be loaded.
    unsafe fn compile_table_field(
        &mut self,
        pair: Pair<'_>,
        slot: Slot,
    ) -> Result<(), CompileError> {
        let placement = FieldPlacement::Table(slot);
        let resolved =
            resolve::pair(self.schema, &pair, placement).map_err(|refusal| CompileError {
                path: pair.member_path.path_from_root.clone(),
                refusal,
            })?;
        let MemberPath {
            member,
            path_from_root,
            ..
        } = pair.member_path;
        let (kind, member_kind, field_kind) = match resolved {
            Resolved::Value {
                kind,
                member_kind,
                field_kind,
            } => (kind, member_kind, field_kind),
            Resolved::Nested { object: nested } => {
                return unsafe { self.compile_nested(member, nested, slot, &path_from_root) };
            }
            Resolved::Repeated {
                element,
                number_of_elements,
            } => unsafe {
                self.compile_repeated(member, element, number_of_elements, &path_from_root)?
            },
        };

        let index = self
            .compiled
            .add_value(kind, member_kind, placement, field_kind);
        self.compiled.flatbuffer.add_table_value(slot, index);

        Ok(())
    }

    /// Compiles a nested message that a struct in a slot of a table holds.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    unsafe fn compile_struct(
        &mut self,
        object: Object<'a>,
        message: *const MessageMembers,
        slot: Slot,
        message_path: &str,
    ) -> Result<(), CompileError> {
        self.compiled.flatbuffer.add_struct(
            slot,
            object.bytesize() as u16,
            object.minalign() as u16,
        );

        let start = FieldPlacement::Struct {
            slot,
            offset: START_OF_STRUCT,
        };
        unsafe { self.compile_struct_fields(object, start, message, message_path) }
    }

    /// Compiles the fields of the struct `object` with the members of a message.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    unsafe fn compile_struct_fields(
        &mut self,
        object: Object<'a>,
        start: FieldPlacement,
        message: *const MessageMembers,
        message_path: &str,
    ) -> Result<(), CompileError> {
        let pairing = unsafe { self.pair_members_with_fields(object, message, message_path)? };
        for entry in pairing.entries {
            match entry {
                PairingEntry::Pair(pair) => {
                    let placement =
                        place_in_struct(start, &pair.field_path.through, pair.field_path.field);
                    unsafe { self.compile_struct_field(pair, placement)? };
                }
                PairingEntry::MemberConstant(constant) => self.compile_member_constant(constant)?,
                PairingEntry::FieldConstant(_) => {
                    unreachable!("a struct holds no field with a constant")
                }
            }
        }

        Ok(())
    }

    /// Compiles the member and the struct field of `pair`.
    ///
    /// # Safety
    ///
    /// The introspection typesupport of the member of `pair` must be loaded.
    unsafe fn compile_struct_field(
        &mut self,
        pair: Pair<'_>,
        placement: FieldPlacement,
    ) -> Result<(), CompileError> {
        let resolved =
            resolve::pair(self.schema, &pair, placement).map_err(|refusal| CompileError {
                path: pair.member_path.path_from_root.clone(),
                refusal,
            })?;
        let MemberPath {
            member,
            path_from_root,
            ..
        } = pair.member_path;

        let (kind, member_kind, field_kind) = match resolved {
            Resolved::Value {
                kind,
                member_kind,
                field_kind,
            } => (kind, member_kind, field_kind),

            // Add the values of a nested message that a nested struct holds.
            // The nested struct starts where the field is placed.
            Resolved::Nested { object: nested } => {
                let message = unsafe { introspection::message(member) };
                return unsafe {
                    self.compile_struct_fields(nested, placement, message, &path_from_root)
                };
            }

            Resolved::Repeated { .. } => unreachable!("a struct holds no sequence of messages"),
        };
        let index = self
            .compiled
            .add_value(kind, member_kind, placement, field_kind);
        self.compiled.flatbuffer.add_struct_value(placement, index);

        Ok(())
    }

    /// Compiles the nested message of `member` that the table or the struct
    /// `nested` in `slot` holds.
    ///
    /// # Safety
    ///
    /// The introspection typesupport of `member` must be loaded.
    unsafe fn compile_nested(
        &mut self,
        member: &MessageMember,
        nested: Object<'a>,
        slot: Slot,
        member_path: &str,
    ) -> Result<(), CompileError> {
        let message = unsafe { introspection::message(member) };
        if nested.is_struct() {
            unsafe { self.compile_struct(nested, message, slot, member_path) }
        } else {
            let placement = TablePlacement::Nested(slot);
            unsafe { self.compile_table(nested, message, placement, member_path) }
        }
    }

    /// Compiles the message that `member` repeats and that a vector of the
    /// table or the struct `element` holds.
    ///
    /// # Safety
    ///
    /// The introspection typesupport of `member` must be loaded.
    unsafe fn compile_repeated(
        &mut self,
        member: &MessageMember,
        element: Object<'a>,
        number_of_elements: Option<u32>,
        member_path: &str,
    ) -> Result<(Kind, cdr::MemberKind, flatbuffer::FieldKind), CompileError> {
        let message = unsafe { introspection::message(member) };
        let (model, field_kind) = if element.is_struct() {
            let model = unsafe { self.compile_repeated_struct(element, message, member_path)? };
            (model, flatbuffer::FieldKind::StructVector(model))
        } else {
            let model = unsafe { self.compile_repeated_table(element, message, member_path)? };
            (model, flatbuffer::FieldKind::TableVector(model))
        };
        let (kind, member_kind) = match number_of_elements {
            None => (
                Kind::MessageSequence(model),
                cdr::MemberKind::MessageSequence(model),
            ),
            Some(number_of_elements) => (
                Kind::MessageArray {
                    model,
                    number_of_elements,
                },
                cdr::MemberKind::MessageArray {
                    model,
                    number_of_elements,
                },
            ),
        };

        Ok((kind, member_kind, field_kind))
    }

    /// Compiles a message that a table holds as the element of a sequence.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    unsafe fn compile_repeated_table(
        &mut self,
        object: Object<'a>,
        message: *const MessageMembers,
        message_path: &str,
    ) -> Result<ModelIndex, CompileError> {
        // Compile the message like a root message.
        let mut compiler = Compiler {
            schema: self.schema,
            overlays: self.overlays,
            compiled: Compiled::default(),
        };
        unsafe { compiler.compile_table(object, message, TablePlacement::Root, message_path)? };

        Ok(self.compiled.add_repeated(compiler.compiled))
    }

    /// Compiles a message that a struct holds as the element of a sequence.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    unsafe fn compile_repeated_struct(
        &mut self,
        object: Object<'a>,
        message: *const MessageMembers,
        message_path: &str,
    ) -> Result<ModelIndex, CompileError> {
        // Compile the message with the struct as the root of its layout.
        let mut compiler = Compiler {
            schema: self.schema,
            overlays: self.overlays,
            compiled: Compiled::default(),
        };
        compiler.compiled.flatbuffer.root = flatbuffer::RootObject::Struct {
            number_of_bytes: object.bytesize() as u16,
            alignment: object.minalign() as u16,
            values: Vec::new(),
        };
        let start = FieldPlacement::VectorElement {
            offset: START_OF_STRUCT,
        };
        unsafe { compiler.compile_struct_fields(object, start, message, message_path)? };

        compiler.compiled.flatbuffer.sort_struct_values();
        compiler.compiled.flatbuffer.update_plan();

        Ok(self.compiled.add_repeated(compiler.compiled))
    }

    /// Compiles the member of `constant` as a constant with no corresponding
    /// field.
    fn compile_member_constant(
        &mut self,
        constant: MemberConstant<'_>,
    ) -> Result<(), CompileError> {
        let MemberConstant { member_path, value } = constant;
        let constant = resolve::member_constant(member_path.member, value).map_err(|refusal| {
            CompileError {
                path: member_path.path_from_root,
                refusal,
            }
        })?;
        self.compiled.cdr.add_constant(constant);

        Ok(())
    }

    /// Compiles the field of `constant` as a constant with no corresponding
    /// member.
    fn compile_field_constant(
        &mut self,
        table: TableIndex,
        constant: FieldConstant<'_>,
        message_path: &str,
    ) -> Result<(), CompileError> {
        let FieldConstant { field, value } = constant;
        let constant = resolve::field_constant(field, value).map_err(|refusal| CompileError {
            path: join_path(message_path, field.name()),
            refusal,
        })?;
        self.compiled
            .flatbuffer
            .add_table_constant(table, field.offset(), constant);

        Ok(())
    }

    /// Pairs the members of `message` with the fields of `object`.
    ///
    /// # Safety
    ///
    /// The introspection typesupport that `message` points into must be loaded.
    unsafe fn pair_members_with_fields(
        &self,
        object: Object<'a>,
        message: *const MessageMembers,
        message_path: &str,
    ) -> Result<Pairing<'a>, CompileError> {
        let message_type = unsafe { introspection::message_type(message) };
        let overlay = self
            .overlays
            .get(&message_type, object.name())
            .unwrap_or(Overlay::empty());

        unsafe { Pairing::of(self.schema, object, message, overlay, message_path) }
    }

    /// Places the field of `pair` below the table at `table`.
    ///
    /// The tables and structs along the path of the field are added to the
    /// layout.
    fn place_table_field(&mut self, table: TableIndex, pair: &Pair<'_>) -> FieldPlacement {
        let mut table = table;
        let mut through = pair.field_path.through.iter();

        while let Some(nested) = through.next() {
            let slot = Slot {
                table,
                vtable_offset: nested.offset(),
            };
            let object = schema::object(self.schema, *nested)
                .expect("a field on a path holds a table or a struct");
            if object.is_struct() {
                self.compiled.flatbuffer.add_struct(
                    slot,
                    object.bytesize() as u16,
                    object.minalign() as u16,
                );
                let start = FieldPlacement::Struct {
                    slot,
                    offset: START_OF_STRUCT,
                };
                return place_in_struct(start, through.as_slice(), pair.field_path.field);
            }
            table = self.compiled.flatbuffer.add_nested_table(slot);
        }

        FieldPlacement::Table(Slot {
            table,
            vtable_offset: pair.field_path.field.offset(),
        })
    }
}

/// The offset of the first byte of a struct.
const START_OF_STRUCT: StructOffset = StructOffset(0);

/// The placement of `field` below the struct that starts at `start`.
///
/// `through` are the fields of the nested structs that lead to the field.
fn place_in_struct(
    start: FieldPlacement,
    through: &[reflection::Field<'_>],
    field: reflection::Field<'_>,
) -> FieldPlacement {
    let offset_in_struct: u16 =
        through.iter().map(|field| field.offset()).sum::<u16>() + field.offset();
    match start {
        FieldPlacement::Struct { slot, offset } => FieldPlacement::Struct {
            slot,
            offset: StructOffset(offset.0 + offset_in_struct),
        },
        FieldPlacement::VectorElement { offset } => FieldPlacement::VectorElement {
            offset: StructOffset(offset.0 + offset_in_struct),
        },
        FieldPlacement::Table(_) => unreachable!("a struct starts in a struct"),
    }
}
