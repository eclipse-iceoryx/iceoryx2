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

use flatbuffers::{
    Allocator, FlatBufferBuilder, Push, PushAlignment, TableFinishedWIPOffset,
    TableUnfinishedWIPOffset, UOffsetT, UnionWIPOffset, VOffsetT, WIPOffset,
};
use iceoryx2_log::{fail, origin};

use super::layout::{
    FieldKind, FieldPlacement, Layout, RootObject, Scope, StructIndex, StructOffset, TableIndex,
    TablePlacement,
};
use crate::model::{
    ByteOrder, Constant, ConstantIndex, ElementOrder, MessageWriter, OutOfRange, ScalarElements,
    ScalarType, ScalarValue, Step, ValueIndex,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// The type of a field cannot represent the value of its member.
    OutOfRange,
}

impl core::fmt::Display for WriteError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "WriteError::{self:?}")
    }
}

impl core::error::Error for WriteError {}

impl From<OutOfRange> for WriteError {
    fn from(_: OutOfRange) -> Self {
        WriteError::OutOfRange
    }
}

/// Writes the values of a layout into a flatbuffer.
pub struct Writer<'a, 'fbb, A: Allocator> {
    layout: &'a Layout,
    builder: &'a mut FlatBufferBuilder<'fbb, A>,
    root: RootDestination<'a>,
    /// The offsets of the values that are written before their table. Each
    /// offset is kept with the vtable offset of the slot that refers to it.
    value_offsets: Vec<(VOffsetT, WIPOffset<UnionWIPOffset>)>,
    /// The offsets of the elements that are written before their vector.
    element_offsets: Vec<WIPOffset<UnionWIPOffset>>,
    /// The offsets of the tables that are written. By table index.
    table_offsets: Vec<Option<WIPOffset<TableFinishedWIPOffset>>>,
    /// The start of the table that is open.
    open_table: Option<WIPOffset<TableUnfinishedWIPOffset>>,
    open_struct: Option<OpenStruct>,
}

impl<'a, 'fbb, A: Allocator> Writer<'a, 'fbb, A> {
    /// Creates a writer of the values described by `layout` into the provided
    /// `builder`.
    pub fn new(layout: &'a Layout, builder: &'a mut FlatBufferBuilder<'fbb, A>) -> Self {
        Self::with_root(layout, builder, RootDestination::Flatbuffer)
    }

    fn with_root(
        layout: &'a Layout,
        builder: &'a mut FlatBufferBuilder<'fbb, A>,
        root: RootDestination<'a>,
    ) -> Self {
        Self {
            layout,
            builder,
            root,
            value_offsets: Vec::new(),
            element_offsets: Vec::new(),
            table_offsets: vec![None; layout.tables.len()],
            open_table: None,
            open_struct: None,
        }
    }

    /// Saves the offset of the string or vector value at `index` for the
    /// table that holds it.
    fn save_offset(&mut self, index: ValueIndex, offset: WIPOffset<UnionWIPOffset>) {
        let FieldPlacement::Table(slot) = self.layout.field(index).placement else {
            unreachable!("a string or a vector sits in the slot of a table")
        };
        self.value_offsets.push((slot.vtable_offset, offset));
    }

    fn open_table(&mut self, table: TableIndex) {
        // Collect the offsets of the tables nested in this table.
        for (nested, table_offset) in self.layout.tables.iter().zip(&self.table_offsets) {
            let TablePlacement::Nested(slot) = nested.placement else {
                continue;
            };
            if slot.table == table {
                let table_offset =
                    table_offset.expect("a nested table is written before the table that holds it");
                self.value_offsets
                    .push((slot.vtable_offset, table_offset.as_union_value()));
            }
        }

        // Everything from here to the end of the table sits inside it.
        self.open_table = Some(self.builder.start_table());

        // Refer to the strings, vectors and nested tables written before by
        // their offsets.
        for (vtable_offset, value_offset) in self.value_offsets.drain(..) {
            self.builder.push_slot_always(vtable_offset, value_offset);
        }
    }

    fn open_struct(&mut self, index: StructIndex) {
        let entry = &self.layout.structs[usize::from(index.0)];
        align(
            self.builder,
            usize::from(entry.number_of_bytes),
            usize::from(entry.alignment),
        );
        self.open_struct = Some(OpenStruct {
            destination: StructDestination::Slot(entry.slot.vtable_offset),
            position: usize::from(entry.number_of_bytes),
        });
    }

    fn open_root_struct(&mut self) {
        let RootObject::Struct {
            number_of_bytes, ..
        } = &self.layout.root
        else {
            unreachable!("the root of the layout is a struct")
        };
        self.open_struct = Some(OpenStruct {
            destination: StructDestination::Vector,
            position: usize::from(*number_of_bytes),
        });
    }

    /// Pushes the padding between the value that starts at `offset` with
    /// `number_of_bytes` and the value pushed before.
    ///
    /// Returns the builder and the open struct, which takes the bytes of the
    /// value next.
    fn pad_struct_value(
        &mut self,
        offset: StructOffset,
        number_of_bytes: usize,
    ) -> (&mut FlatBufferBuilder<'fbb, A>, &mut OpenStruct) {
        let open = self
            .open_struct
            .as_mut()
            .expect("the struct of the value is open");
        let end = usize::from(offset.0) + number_of_bytes;
        push_padding(self.builder, open.destination, &mut open.position, end);

        (&mut *self.builder, open)
    }

    fn close_struct(&mut self) {
        let mut open = self.open_struct.take().expect("the struct is open");

        // Push the padding before the first value.
        push_padding(self.builder, open.destination, &mut open.position, 0);
    }

    fn close_table(&mut self, table: TableIndex) {
        let start = self.open_table.take().expect("the table is open");
        let table_offset = self.builder.end_table(start);
        self.table_offsets[usize::from(table.0)] = Some(table_offset);

        if self.layout.table(table).placement == TablePlacement::Root {
            match &mut self.root {
                RootDestination::Flatbuffer => self.builder.finish(table_offset, None),
                RootDestination::Element(element_offsets) => {
                    element_offsets.push(table_offset.as_union_value())
                }
            }
        }
    }
}

impl<'a, 'fbb, A: Allocator> MessageWriter for Writer<'a, 'fbb, A> {
    type Error = WriteError;
    type Scope = Scope;
    type Plan = core::iter::Copied<core::slice::Iter<'a, Step<Scope>>>;
    type Element<'b>
        = Writer<'b, 'fbb, A>
    where
        Self: 'b;

    fn plan(&self) -> Self::Plan {
        let layout: &'a Layout = self.layout;

        layout.plan.iter().copied()
    }

    fn open_scope(&mut self, scope: Scope) -> Result<(), WriteError> {
        match scope {
            Scope::Table(table) => self.open_table(table),
            Scope::Struct(index) => self.open_struct(index),
            Scope::RootStruct => self.open_root_struct(),
        }

        Ok(())
    }

    fn close_scope(&mut self, scope: Scope) -> Result<(), WriteError> {
        match scope {
            Scope::Table(table) => self.close_table(table),
            Scope::Struct(_) | Scope::RootStruct => self.close_struct(),
        }

        Ok(())
    }

    /// Writes the scalar value at `index`.
    ///
    /// A scalar of a table is omitted when it is at its default.
    fn write_scalar(&mut self, index: ValueIndex, value: ScalarValue) -> Result<(), WriteError> {
        let origin = origin!("flatbuffer::Writer::write_scalar");

        let field = self.layout.field(index);
        let FieldKind::Scalar {
            scalar_type,
            default,
        } = field.kind
        else {
            unreachable!("the value is a scalar in the model")
        };
        let value = fail!(
            from origin,
            when value.convert(scalar_type),
            to WriteError,
            "The scalar value {} does not fit its field", index.0
        );

        match field.placement {
            FieldPlacement::Table(slot) => {
                if value != default {
                    write_scalar(self.builder, slot.vtable_offset, value);
                }
            }
            FieldPlacement::Struct { offset, .. } | FieldPlacement::VectorElement { offset } => {
                let bytes = &value.to_le_bytes()[..scalar_type.number_of_bytes()];
                let (builder, open) = self.pad_struct_value(offset, bytes.len());
                push_bytes(builder, open.destination, &mut open.position, bytes);
            }
        }

        Ok(())
    }

    fn write_string(&mut self, index: ValueIndex, bytes: &[u8]) -> Result<(), WriteError> {
        let offset = self.builder.create_byte_string(bytes).as_union_value();
        self.save_offset(index, offset);

        Ok(())
    }

    /// Writes the constant at `index` into its field.
    ///
    /// A string is written before its table and a scalar into the open table.
    fn write_constant(&mut self, index: ConstantIndex) -> Result<(), WriteError> {
        let field = self.layout.constant(index);
        match &field.constant {
            Constant::Scalar(value) => {
                write_scalar(self.builder, field.slot.vtable_offset, *value);
            }
            Constant::String(string) => {
                let offset = self.builder.create_string(string).as_union_value();
                self.value_offsets.push((field.slot.vtable_offset, offset));
            }
        }

        Ok(())
    }

    /// Writes the elements of the scalar vector or scalar array value at
    /// `index`.
    ///
    /// An array without elements is left zero.
    fn write_scalar_elements(
        &mut self,
        index: ValueIndex,
        elements: ScalarElements<'_>,
    ) -> Result<(), WriteError> {
        let origin = origin!("flatbuffer::Writer::write_scalar_elements");

        let field = self.layout.field(index);
        match (field.kind, field.placement) {
            (FieldKind::ScalarVector(scalar_type), _) => {
                let offset = fail!(
                    from origin,
                    when write_scalar_vector(self.builder, scalar_type, elements),
                    to WriteError,
                    "An element of the value {} does not fit its field", index.0
                );
                self.save_offset(index, offset);
            }
            (
                FieldKind::ScalarArray {
                    scalar_type,
                    number_of_elements,
                },
                FieldPlacement::Struct { offset, .. } | FieldPlacement::VectorElement { offset },
            ) => {
                let number_of_bytes = number_of_elements as usize * scalar_type.number_of_bytes();
                let (builder, open) = self.pad_struct_value(offset, number_of_bytes);

                // Left zero if no elements to push.
                let number_of_source_bytes =
                    number_of_elements as usize * elements.scalar_type.number_of_bytes();
                if elements.bytes.len() == number_of_source_bytes {
                    fail!(
                        from origin,
                        when push_scalar_elements(builder, open.destination, &mut open.position, scalar_type, elements),
                        to WriteError,
                        "An element of the value {} does not fit its field", index.0
                    );
                }
            }
            _ => unreachable!("the value holds scalar elements in the model"),
        }

        Ok(())
    }

    fn begin_string_elements(
        &mut self,
        _index: ValueIndex,
        _number_of_elements: usize,
    ) -> Result<(), WriteError> {
        self.element_offsets.clear();

        Ok(())
    }

    /// Writes the next string of the started vector of strings.
    ///
    /// The strings are written first. The vector then refers to them by their
    /// offsets.
    fn write_string_element(&mut self, bytes: &[u8]) -> Result<(), WriteError> {
        let offset = self.builder.create_byte_string(bytes).as_union_value();
        self.element_offsets.push(offset);

        Ok(())
    }

    fn end_string_elements(
        &mut self,
        index: ValueIndex,
        _number_of_elements: usize,
    ) -> Result<(), WriteError> {
        let offset = self
            .builder
            .create_vector(self.element_offsets.as_slice())
            .as_union_value();
        self.save_offset(index, offset);

        Ok(())
    }

    /// Starts the vector of tables or the vector of structs at `index`.
    ///
    /// The table of each element is written first. The vector then refers to
    /// them by their offsets. Structs are written into the vector one after
    /// the other, aligned as a whole, and the builder needs the last one
    /// first.
    fn begin_message_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<ElementOrder, WriteError> {
        match self.layout.field(index).kind {
            FieldKind::TableVector(_) => {
                self.element_offsets.clear();

                Ok(ElementOrder::FirstToLast)
            }
            FieldKind::StructVector(model) => {
                let RootObject::Struct {
                    number_of_bytes,
                    alignment,
                    ..
                } = &self.layout.repeated(model).root
                else {
                    unreachable!("the elements of a vector of structs are structs")
                };
                let number_of_vector_bytes = number_of_elements * usize::from(*number_of_bytes);
                self.builder.start_vector::<u8>(number_of_vector_bytes);
                align(
                    self.builder,
                    number_of_vector_bytes,
                    usize::from(*alignment),
                );

                Ok(ElementOrder::LastToFirst)
            }
            _ => unreachable!("the value holds message elements in the model"),
        }
    }

    fn message_element_writer(&mut self, index: ValueIndex) -> Writer<'_, 'fbb, A> {
        let (FieldKind::TableVector(model) | FieldKind::StructVector(model)) =
            self.layout.field(index).kind
        else {
            unreachable!("the value holds message elements in the model")
        };

        Writer::with_root(
            self.layout.repeated(model),
            self.builder,
            RootDestination::Element(&mut self.element_offsets),
        )
    }

    fn end_message_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), WriteError> {
        let offset = match self.layout.field(index).kind {
            FieldKind::TableVector(_) => self
                .builder
                .create_vector(self.element_offsets.as_slice())
                .as_union_value(),
            FieldKind::StructVector(_) => self
                .builder
                .end_vector::<u8>(number_of_elements)
                .as_union_value(),
            _ => unreachable!("the value holds message elements in the model"),
        };
        self.save_offset(index, offset);

        Ok(())
    }
}

/// Where the root table of a writer goes once it is written.
enum RootDestination<'a> {
    /// The table is the root of the flatbuffer. The flatbuffer is finished
    /// with it.
    Flatbuffer,
    /// The table is an element of a vector of tables. Its offset is added to
    /// the list.
    Element(&'a mut Vec<WIPOffset<UnionWIPOffset>>),
}

/// The struct that takes the values written next.
struct OpenStruct {
    destination: StructDestination,
    /// The number of bytes from the start of the struct that are not written
    /// yet.
    position: usize,
}

/// Where a struct that is pushed into the builder should be placed.
#[derive(Debug, Clone, Copy)]
enum StructDestination {
    /// A slot of the open table.
    Slot(VOffsetT),
    /// The open vector.
    Vector,
}

/// Writes `value` into the slot at `vtable_offset` of the open table.
fn write_scalar<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    vtable_offset: VOffsetT,
    value: ScalarValue,
) {
    match value {
        ScalarValue::Bool(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::U8(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::I8(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::U16(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::I16(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::U32(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::I32(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::U64(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::I64(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::F32(value) => builder.push_slot_always(vtable_offset, value),
        ScalarValue::F64(value) => builder.push_slot_always(vtable_offset, value),
    }
}

/// Writes `elements` as a vector of the type `scalar_type`.
///
/// Returns the offset of the vector. Fails when an element does not fit the
/// type.
fn write_scalar_vector<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    scalar_type: ScalarType,
    elements: ScalarElements<'_>,
) -> Result<WIPOffset<UnionWIPOffset>, OutOfRange> {
    if elements.scalar_type != scalar_type {
        return write_converted_scalar_vector(builder, scalar_type, elements);
    }

    macro_rules! vector {
        ($ty:ty) => {{
            // Copy the elements as-is if they are in the byte order of the
            // host at an address aligned to their type.
            if elements.byte_order == ByteOrder::HOST {
                // SAFETY: every bit pattern is a value of the type.
                let (before, typed, after) = unsafe { elements.bytes.align_to::<$ty>() };
                if before.is_empty() && after.is_empty() {
                    return Ok(builder.create_vector(typed).as_union_value());
                }
            }

            // Push the elements one by one otherwise.
            let typed = elements.bytes.chunks_exact(size_of::<$ty>()).map(|bytes| {
                let bytes = bytes.try_into().expect("a chunk holds one element");
                match elements.byte_order {
                    ByteOrder::Little => <$ty>::from_le_bytes(bytes),
                    ByteOrder::Big => <$ty>::from_be_bytes(bytes),
                }
            });
            builder.create_vector_from_iter(typed).as_union_value()
        }};
    }

    Ok(match scalar_type {
        ScalarType::Bool | ScalarType::U8 => builder.create_vector(elements.bytes).as_union_value(),
        ScalarType::I8 => vector!(i8),
        ScalarType::U16 => vector!(u16),
        ScalarType::I16 => vector!(i16),
        ScalarType::U32 => vector!(u32),
        ScalarType::I32 => vector!(i32),
        ScalarType::U64 => vector!(u64),
        ScalarType::I64 => vector!(i64),
        ScalarType::F32 => vector!(f32),
        ScalarType::F64 => vector!(f64),
    })
}

/// Writes `elements` of another type as a vector of the type `scalar_type`.
fn write_converted_scalar_vector<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    scalar_type: ScalarType,
    elements: ScalarElements<'_>,
) -> Result<WIPOffset<UnionWIPOffset>, OutOfRange> {
    let number_of_bytes = scalar_type.number_of_bytes();
    let source_elements = elements
        .bytes
        .chunks_exact(elements.scalar_type.number_of_bytes());
    let number_of_elements = source_elements.len();

    // A vector is written from its last element to its first, followed by
    // its number of elements.
    align(
        builder,
        number_of_elements * number_of_bytes,
        number_of_bytes.max(size_of::<UOffsetT>()),
    );
    for bytes in source_elements.rev() {
        let value = ScalarValue::from_bytes(elements.scalar_type, bytes, elements.byte_order)
            .convert(scalar_type)?;
        for byte in value.to_le_bytes()[..number_of_bytes].iter().rev() {
            builder.push(*byte);
        }
    }

    Ok(builder
        .push(number_of_elements as UOffsetT)
        .as_union_value())
}

/// Pushes `elements` as the type `scalar_type` into a struct last to first from
/// `position` back.
///
/// Fails when an element does not fit the type.
fn push_scalar_elements<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    destination: StructDestination,
    position: &mut usize,
    scalar_type: ScalarType,
    elements: ScalarElements<'_>,
) -> Result<(), OutOfRange> {
    let is_copyable = elements.scalar_type == scalar_type
        && (elements.byte_order == ByteOrder::Little || scalar_type.number_of_bytes() == 1);

    if is_copyable {
        // The elements lie in the type and byte order of the flatbuffer.
        push_bytes(builder, destination, position, elements.bytes);
    } else {
        // The elements have another type or byte order.
        for bytes in elements
            .bytes
            .chunks_exact(elements.scalar_type.number_of_bytes())
            .rev()
        {
            let value = ScalarValue::from_bytes(elements.scalar_type, bytes, elements.byte_order);
            let value = value.convert(scalar_type)?;
            push_bytes(
                builder,
                destination,
                position,
                &value.to_le_bytes()[..scalar_type.number_of_bytes()],
            );
        }
    }

    Ok(())
}

/// Pushes zeros into a struct from `position` back to `end`.
fn push_padding<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    destination: StructDestination,
    position: &mut usize,
    end: usize,
) {
    while *position > end {
        push_byte(builder, destination, position, 0);
    }
}

/// Pushes `bytes` into a struct last to first from `position` back.
fn push_bytes<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    destination: StructDestination,
    position: &mut usize,
    bytes: &[u8],
) {
    for byte in bytes.iter().rev() {
        push_byte(builder, destination, position, *byte);
    }
}

/// Pushes the byte before `position` into a struct.
fn push_byte<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    destination: StructDestination,
    position: &mut usize,
    byte: u8,
) {
    *position -= 1;
    match (*position, destination) {
        // The first byte of a struct in a slot is pushed through the slot,
        // which then refers to the start of the struct.
        (0, StructDestination::Slot(vtable_offset)) => {
            builder.push_slot_always(vtable_offset, byte)
        }
        _ => {
            builder.push(byte);
        }
    }
}

/// Pads the builder so that the `number_of_bytes` pushed next start at a
/// multiple of `alignment` in the finished flatbuffer.
fn align<A: Allocator>(
    builder: &mut FlatBufferBuilder<'_, A>,
    number_of_bytes: usize,
    alignment: usize,
) {
    match alignment {
        1 => {
            builder.push(Align::<1>);
        }
        2 => {
            builder.push(Align::<2>);
        }
        4 => {
            builder.push(Align::<4>);
        }
        8 => {
            builder.push(Align::<8>);
        }
        16 => {
            builder.push(Align::<16>);
        }
        other => unreachable!("a flatbuffer aligns to at most 16 bytes, not {other}"),
    }
    while !(builder.unfinished_data().len() + number_of_bytes).is_multiple_of(alignment) {
        builder.push(0u8);
    }
}

/// A value of no bytes whose push tells the builder that the flatbuffer holds
/// data aligned to `N` bytes.
struct Align<const N: usize>;

impl<const N: usize> Push for Align<N> {
    type Output = Self;

    unsafe fn push(&self, _dst: &mut [u8], _written_len: usize) {}

    fn size() -> usize {
        0
    }

    fn alignment() -> PushAlignment {
        PushAlignment::new(N)
    }
}
