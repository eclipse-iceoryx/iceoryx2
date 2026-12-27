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

use iceoryx2_integrations_ros2_link_adapter::cdr::writer;
use iceoryx2_link_backend::wire::region::{ForwardRegion, ResizeError};
use iceoryx2_log::{fail, origin};

use super::layout::{Layout, MemberKind, OrderEntry, Scope};
use crate::model::{
    ByteOrder, Constant, ConstantIndex, ElementOrder, MessageWriter, OutOfRange, ScalarElements,
    ScalarType, ScalarValue, Step, ValueIndex,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// The CDR cannot be written into the provided region.
    Region(ResizeError),
    /// A string or a sequence exceeds its length prefix.
    TooLong,
    /// The source of an array holds another number of elements than the
    /// array does.
    ArrayLength { expected: usize, actual: usize },
    /// The type of a member cannot represent the value of its field.
    OutOfRange,
}

impl core::fmt::Display for WriteError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "WriteError::{self:?}")
    }
}

impl core::error::Error for WriteError {}

impl From<writer::ScalarError> for WriteError {
    fn from(error: writer::ScalarError) -> Self {
        match error {
            writer::ScalarError::Region(error) => WriteError::Region(error),
        }
    }
}

impl From<writer::StringError> for WriteError {
    fn from(error: writer::StringError) -> Self {
        match error {
            writer::StringError::Region(error) => WriteError::Region(error),
            writer::StringError::TooLong => WriteError::TooLong,
        }
    }
}

impl From<writer::LengthError> for WriteError {
    fn from(error: writer::LengthError) -> Self {
        match error {
            writer::LengthError::Region(error) => WriteError::Region(error),
            writer::LengthError::TooLong => WriteError::TooLong,
        }
    }
}

impl From<writer::SequenceError> for WriteError {
    fn from(error: writer::SequenceError) -> Self {
        match error {
            writer::SequenceError::Region(error) => WriteError::Region(error),
            writer::SequenceError::TooLong => WriteError::TooLong,
        }
    }
}

impl From<OutOfRange> for WriteError {
    fn from(_: OutOfRange) -> Self {
        WriteError::OutOfRange
    }
}

/// Writes the values of a layout as CDR.
pub struct Writer<'a, R: ForwardRegion> {
    layout: &'a Layout,
    writer: &'a mut writer::Writer<R>,
}

impl<'a, R: ForwardRegion> Writer<'a, R> {
    /// Creates a writer of the values described by `layout` into the provided
    /// `writer`.
    pub fn new(layout: &'a Layout, writer: &'a mut writer::Writer<R>) -> Self {
        Self { layout, writer }
    }
}

impl<'a, R: ForwardRegion> MessageWriter for Writer<'a, R> {
    type Error = WriteError;
    type Scope = Scope;
    type Plan = Plan<'a>;
    type Element<'b>
        = Writer<'b, R>
    where
        Self: 'b;

    fn plan(&self) -> Plan<'a> {
        Plan {
            order: self.layout.order.iter(),
        }
    }

    fn open_scope(&mut self, scope: Scope) -> Result<(), WriteError> {
        match scope {}
    }

    fn close_scope(&mut self, scope: Scope) -> Result<(), WriteError> {
        match scope {}
    }

    fn write_scalar(&mut self, index: ValueIndex, value: ScalarValue) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::write_scalar");

        let value = match self.layout.member(index).kind {
            MemberKind::Scalar(scalar_type) => fail!(
                from origin,
                when value.convert(scalar_type),
                to WriteError,
                "The scalar value {} does not fit its member", index.0
            ),
            MemberKind::ScaledScalar {
                scalar_type,
                factor,
            } => fail!(
                from origin,
                when value.multiply(scalar_type, factor),
                to WriteError,
                "The scalar value {} times {} does not fit its member", index.0, factor
            ),
            MemberKind::String
            | MemberKind::ScalarSequence(_)
            | MemberKind::ScalarArray { .. }
            | MemberKind::StringSequence
            | MemberKind::StringArray { .. }
            | MemberKind::MessageSequence(_)
            | MemberKind::MessageArray { .. } => {
                unreachable!("the value is a scalar in the model")
            }
        };
        fail!(
            from origin,
            when write_scalar(self.writer, value),
            to WriteError,
            "Unable to write the scalar value {}", index.0
        );

        Ok(())
    }

    fn write_string(&mut self, index: ValueIndex, bytes: &[u8]) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::write_string");

        fail!(
            from origin,
            when write_string(self.writer, bytes),
            to WriteError,
            "Unable to write the string value {}", index.0
        );

        Ok(())
    }

    fn write_constant(&mut self, index: ConstantIndex) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::write_constant");

        fail!(
            from origin,
            when write_constant(self.writer, self.layout.constant(index)),
            "Unable to write the constant {}", index.0
        );

        Ok(())
    }

    fn write_scalar_elements(
        &mut self,
        index: ValueIndex,
        elements: ScalarElements<'_>,
    ) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::write_scalar_elements");

        match self.layout.member(index).kind {
            MemberKind::ScalarSequence(scalar_type) => {
                fail!(
                    from origin,
                    when write_scalar_sequence(self.writer, scalar_type, elements),
                    "Unable to write the scalar sequence value {}", index.0
                );
            }
            MemberKind::ScalarArray {
                scalar_type,
                number_of_elements,
            } => {
                let actual = elements.bytes.len() / elements.scalar_type.number_of_bytes();
                fail!(
                    from origin,
                    when require_array_length(number_of_elements, actual),
                    "The source of the scalar array value {} holds {} elements", index.0, actual
                );
                fail!(
                    from origin,
                    when write_scalar_array(self.writer, scalar_type, number_of_elements, elements),
                    "Unable to write the scalar array value {}", index.0
                );
            }
            MemberKind::Scalar(_)
            | MemberKind::ScaledScalar { .. }
            | MemberKind::String
            | MemberKind::StringSequence
            | MemberKind::StringArray { .. }
            | MemberKind::MessageSequence(_)
            | MemberKind::MessageArray { .. } => {
                unreachable!("the value holds scalar elements in the model")
            }
        }

        Ok(())
    }

    fn begin_string_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::begin_string_elements");

        match self.layout.member(index).kind {
            MemberKind::StringSequence => {
                fail!(
                    from origin,
                    when write_length(self.writer, number_of_elements),
                    to WriteError,
                    "Unable to write the length of the string sequence value {}", index.0
                );
            }
            MemberKind::StringArray {
                number_of_elements: expected,
            } => {
                fail!(
                    from origin,
                    when require_array_length(expected, number_of_elements),
                    "The source of the string array value {} holds {} elements",
                    index.0, number_of_elements
                );
            }
            MemberKind::Scalar(_)
            | MemberKind::ScaledScalar { .. }
            | MemberKind::String
            | MemberKind::ScalarSequence(_)
            | MemberKind::ScalarArray { .. }
            | MemberKind::MessageSequence(_)
            | MemberKind::MessageArray { .. } => {
                unreachable!("the value holds string elements in the model")
            }
        }

        Ok(())
    }

    fn write_string_element(&mut self, bytes: &[u8]) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::write_string_element");

        fail!(
            from origin,
            when write_string(self.writer, bytes),
            to WriteError,
            "Unable to write a string element of {} bytes", bytes.len()
        );

        Ok(())
    }

    fn end_string_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::end_string_elements");

        // An array whose source held no elements is filled with empty
        // strings.
        if let MemberKind::StringArray {
            number_of_elements: expected,
        } = self.layout.member(index).kind
            && number_of_elements == 0
        {
            for _ in 0..expected {
                fail!(
                    from origin,
                    when write_string(self.writer, &[]),
                    to WriteError,
                    "Unable to write an empty string of the string array value {}", index.0
                );
            }
        }

        Ok(())
    }

    fn begin_message_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<ElementOrder, WriteError> {
        let origin = origin!("cdr::Writer::begin_message_elements");

        match self.layout.member(index).kind {
            MemberKind::MessageSequence(_) => {
                fail!(
                    from origin,
                    when write_length(self.writer, number_of_elements),
                    to WriteError,
                    "Unable to write the length of the message sequence value {}", index.0
                );
            }
            MemberKind::MessageArray {
                number_of_elements: expected,
                ..
            } => {
                fail!(
                    from origin,
                    when require_array_length(expected, number_of_elements),
                    "The source of the message array value {} holds {} elements",
                    index.0, number_of_elements
                );
            }
            MemberKind::Scalar(_)
            | MemberKind::ScaledScalar { .. }
            | MemberKind::String
            | MemberKind::ScalarSequence(_)
            | MemberKind::ScalarArray { .. }
            | MemberKind::StringSequence
            | MemberKind::StringArray { .. } => {
                unreachable!("the value holds message elements in the model")
            }
        }

        Ok(ElementOrder::FirstToLast)
    }

    fn message_element_writer(&mut self, index: ValueIndex) -> Writer<'_, R> {
        let (MemberKind::MessageSequence(model) | MemberKind::MessageArray { model, .. }) =
            self.layout.member(index).kind
        else {
            unreachable!("the value holds message elements in the model")
        };

        Writer::new(self.layout.repeated(model), self.writer)
    }

    fn end_message_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), WriteError> {
        let origin = origin!("cdr::Writer::end_message_elements");

        // An array whose source held no elements is filled with zeros.
        if let MemberKind::MessageArray {
            model,
            number_of_elements: expected,
        } = self.layout.member(index).kind
            && number_of_elements == 0
        {
            for _ in 0..expected {
                fail!(
                    from origin,
                    when write_zero_message(self.writer, self.layout.repeated(model)),
                    "Unable to write a message of zeros of the message array value {}", index.0
                );
            }
        }

        Ok(())
    }
}

/// The members of a layout in the order of the CDR bytes.
#[derive(Debug)]
pub struct Plan<'a> {
    order: core::slice::Iter<'a, OrderEntry>,
}

impl Iterator for Plan<'_> {
    type Item = Step<Scope>;

    fn next(&mut self) -> Option<Self::Item> {
        self.order.next().map(|entry| match entry {
            OrderEntry::Value(index) => Step::Value(*index),
            OrderEntry::Constant(index) => Step::Constant(*index),
        })
    }
}

/// Fails when a source of `actual` elements cannot fill an array of
/// `expected` elements.
///
/// A source without elements fills an array of any size.
fn require_array_length(expected: u32, actual: usize) -> Result<(), WriteError> {
    let expected = expected as usize;
    if actual != 0 && actual != expected {
        return Err(WriteError::ArrayLength { expected, actual });
    }

    Ok(())
}

fn write_scalar<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    value: ScalarValue,
) -> Result<(), writer::ScalarError> {
    match value {
        ScalarValue::Bool(value) => writer.write_bool(value),
        ScalarValue::U8(value) => writer.write_u8(value),
        ScalarValue::I8(value) => writer.write_i8(value),
        ScalarValue::U16(value) => writer.write_u16(value),
        ScalarValue::I16(value) => writer.write_i16(value),
        ScalarValue::U32(value) => writer.write_u32(value),
        ScalarValue::I32(value) => writer.write_i32(value),
        ScalarValue::U64(value) => writer.write_u64(value),
        ScalarValue::I64(value) => writer.write_i64(value),
        ScalarValue::F32(value) => writer.write_f32(value),
        ScalarValue::F64(value) => writer.write_f64(value),
    }
}

fn write_string<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    bytes: &[u8],
) -> Result<(), writer::StringError> {
    writer.write_string(bytes)
}

fn write_length<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    number_of_elements: usize,
) -> Result<(), writer::LengthError> {
    writer.write_length(number_of_elements)
}

fn write_constant<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    constant: &Constant,
) -> Result<(), WriteError> {
    match constant {
        Constant::Scalar(value) => write_scalar(writer, *value)?,
        Constant::String(string) => write_string(writer, string.as_bytes())?,
    }

    Ok(())
}

fn write_scalar_sequence<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    scalar_type: ScalarType,
    elements: ScalarElements<'_>,
) -> Result<(), WriteError> {
    if is_copyable(scalar_type, elements) {
        // The elements lie in the type and byte order of the CDR. Copy them in
        // bulk.
        writer.write_sequence(elements.bytes, scalar_type.number_of_bytes())?;
    } else {
        // The elements have another type or byte order. Write them one by one.
        write_length(
            writer,
            elements.bytes.len() / elements.scalar_type.number_of_bytes(),
        )?;
        write_converted_scalars(writer, scalar_type, elements)?;
    }

    Ok(())
}

fn write_scalar_array<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    scalar_type: ScalarType,
    number_of_elements: u32,
    elements: ScalarElements<'_>,
) -> Result<(), WriteError> {
    if elements.bytes.is_empty() {
        // A source without elements is written as zeros.
        let zero = ScalarValue::from_le_bytes(scalar_type, &[0; 8]);
        for _ in 0..number_of_elements {
            write_scalar(writer, zero)?;
        }
    } else if is_copyable(scalar_type, elements) {
        // The elements lie in the type and byte order of the CDR. Copy them in
        // bulk.
        writer.write_array(elements.bytes, scalar_type.number_of_bytes())?;
    } else {
        // The elements have another type or byte order. Write them one by one.
        write_converted_scalars(writer, scalar_type, elements)?;
    }

    Ok(())
}

/// True if the `elements` are in CDR byte order for `scalar_type`.
fn is_copyable(scalar_type: ScalarType, elements: ScalarElements<'_>) -> bool {
    elements.scalar_type == scalar_type
        && (elements.byte_order == ByteOrder::HOST || scalar_type.number_of_bytes() == 1)
}

fn write_converted_scalars<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    scalar_type: ScalarType,
    elements: ScalarElements<'_>,
) -> Result<(), WriteError> {
    for bytes in elements
        .bytes
        .chunks_exact(elements.scalar_type.number_of_bytes())
    {
        let value = ScalarValue::from_bytes(elements.scalar_type, bytes, elements.byte_order);
        write_scalar(writer, value.convert(scalar_type)?)?;
    }

    Ok(())
}

/// Writes a message of `layout` whose scalars are zero and whose strings and
/// sequences are empty.
fn write_zero_message<R: ForwardRegion>(
    writer: &mut writer::Writer<R>,
    layout: &Layout,
) -> Result<(), WriteError> {
    for entry in &layout.order {
        let index = match entry {
            OrderEntry::Value(index) => index,
            OrderEntry::Constant(index) => {
                write_constant(writer, layout.constant(*index))?;
                continue;
            }
        };
        match layout.member(*index).kind {
            MemberKind::Scalar(scalar_type) | MemberKind::ScaledScalar { scalar_type, .. } => {
                write_scalar(writer, ScalarValue::from_le_bytes(scalar_type, &[0; 8]))?;
            }
            MemberKind::String => write_string(writer, &[])?,
            MemberKind::ScalarSequence(_)
            | MemberKind::StringSequence
            | MemberKind::MessageSequence(_) => write_length(writer, 0)?,
            MemberKind::ScalarArray {
                scalar_type,
                number_of_elements,
            } => {
                for _ in 0..number_of_elements {
                    write_scalar(writer, ScalarValue::from_le_bytes(scalar_type, &[0; 8]))?;
                }
            }
            MemberKind::StringArray { number_of_elements } => {
                for _ in 0..number_of_elements {
                    write_string(writer, &[])?;
                }
            }
            MemberKind::MessageArray {
                model,
                number_of_elements,
            } => {
                for _ in 0..number_of_elements {
                    write_zero_message(writer, layout.repeated(model))?;
                }
            }
        }
    }

    Ok(())
}
