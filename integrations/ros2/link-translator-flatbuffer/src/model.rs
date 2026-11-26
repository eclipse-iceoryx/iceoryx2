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

use iceoryx2_log::{fail, origin};

/// A value that the type it is converted to cannot represent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfRange;

impl core::fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "OutOfRange")
    }
}

impl core::error::Error for OutOfRange {}

/// A value that is not a multiple of the factor it is divided by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAMultiple;

impl core::fmt::Display for NotAMultiple {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "NotAMultiple")
    }
}

impl core::error::Error for NotAMultiple {}

/// Describes the values that appear within a message.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Model {
    /// Values that appear once per message without any repetition.
    pub values: Vec<Kind>,
    /// Describes a recurring model of values within a message.
    pub repeated: Vec<Model>,
}

impl Model {
    pub fn value(&self, index: ValueIndex) -> Kind {
        self.values[usize::from(index.0)]
    }

    pub fn repeated(&self, index: ModelIndex) -> &Model {
        &self.repeated[usize::from(index.0)]
    }
}

/// The position of a value in a [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueIndex(pub u16);

/// The position of a repeated model in a [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelIndex(pub u16);

/// The position of a constant in the layout of a format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstantIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Scalar(ScalarType),
    String,
    ScalarSequence(ScalarType),
    ScalarArray {
        scalar_type: ScalarType,
        number_of_elements: u32,
    },
    StringSequence,
    StringArray {
        number_of_elements: u32,
    },
    MessageSequence(ModelIndex),
    MessageArray {
        model: ModelIndex,
        number_of_elements: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Scalar(ScalarValue),
    String(String),
}

/// The interface to retrieve the values described by the model.
pub trait MessageView {
    type Error;

    /// The string elements of a value in their order.
    type StringElementIter<'a>: ExactSizeIterator<Item = Result<&'a [u8], Self::Error>>
    where
        Self: 'a;

    /// The message elements of a value.
    type MessageElements<'a>: MessageElements<Error = Self::Error>
    where
        Self: 'a;

    /// Returns the scalar value at `index`, or an error when the source
    /// cannot provide it.
    fn read_scalar(&self, index: ValueIndex) -> Result<ScalarValue, Self::Error>;

    /// Returns the bytes of the string value at `index`, or an error when
    /// the source cannot provide it.
    fn read_string(&self, index: ValueIndex) -> Result<&[u8], Self::Error>;

    /// Returns the elements of the scalar sequence or scalar array value at
    /// `index`, or an error when the source cannot provide them.
    ///
    /// The source of an array may hold no elements.
    fn read_scalar_elements(&self, index: ValueIndex) -> Result<ScalarElements<'_>, Self::Error>;

    /// Returns the elements of the string sequence or string array value at
    /// `index`, or an error when the source cannot provide them.
    ///
    /// The source of an array may hold no elements.
    fn read_string_elements(
        &self,
        index: ValueIndex,
    ) -> Result<Self::StringElementIter<'_>, Self::Error>;

    /// Returns the elements of the message sequence or message array value at
    /// `index`, or an error when the source cannot provide them.
    ///
    /// The source of an array may hold no elements.
    fn read_message_elements(
        &self,
        index: ValueIndex,
    ) -> Result<Self::MessageElements<'_>, Self::Error>;
}

/// The interface to retrieve the message elements of a value.
pub trait MessageElements {
    type Error;
    type Element<'a>: MessageView<Error = Self::Error>
    where
        Self: 'a;

    fn number_of_elements(&self) -> usize;
    fn element(&self, position: usize) -> Self::Element<'_>;
}

/// The interface to write the values described by the model.
pub trait MessageWriter {
    type Error;

    /// A span of the plan that the writer opens before and closes after the
    /// steps within it.
    type Scope;

    /// The sequence of steps that writes one message.
    type Plan: Iterator<Item = Step<Self::Scope>>;

    /// The writer of one message element of a value.
    type Element<'a>: MessageWriter<Error = Self::Error>
    where
        Self: 'a;

    fn plan(&self) -> Self::Plan;

    fn open_scope(&mut self, scope: Self::Scope) -> Result<(), Self::Error>;

    fn close_scope(&mut self, scope: Self::Scope) -> Result<(), Self::Error>;

    /// Writes the scalar value at `index`.
    fn write_scalar(&mut self, index: ValueIndex, value: ScalarValue) -> Result<(), Self::Error>;

    /// Writes the bytes of the string value at `index`.
    fn write_string(&mut self, index: ValueIndex, bytes: &[u8]) -> Result<(), Self::Error>;

    /// Writes the constant at `index` of the layout of the writer.
    fn write_constant(&mut self, index: ConstantIndex) -> Result<(), Self::Error>;

    /// Writes the elements of the scalar sequence or scalar array value at
    /// `index`.
    ///
    /// The source of an array may hold no elements.
    fn write_scalar_elements(
        &mut self,
        index: ValueIndex,
        elements: ScalarElements<'_>,
    ) -> Result<(), Self::Error>;

    /// Starts the string sequence or string array value at `index`.
    ///
    /// Its elements follow one by one in their order. The source of an array
    /// may hold no elements.
    fn begin_string_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), Self::Error>;

    /// Writes the next element of the started string sequence or string
    /// array.
    fn write_string_element(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;

    fn end_string_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), Self::Error>;

    /// Starts the message sequence or message array value at `index`.
    ///
    /// Returns the order in which its elements have to follow. The source of
    /// an array may hold no elements.
    fn begin_message_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<ElementOrder, Self::Error>;

    /// The writer of the next element of the started message sequence or
    /// message array at `index`.
    fn message_element_writer(&mut self, index: ValueIndex) -> Self::Element<'_>;

    fn end_message_elements(
        &mut self,
        index: ValueIndex,
        number_of_elements: usize,
    ) -> Result<(), Self::Error>;
}

/// A step of the plan of a [`MessageWriter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<S> {
    /// Write the value at the index.
    Value(ValueIndex),
    /// Write the constant at the index. Nothing is read for it.
    Constant(ConstantIndex),
    Open(S),
    Close(S),
}

/// The order in which a [`MessageWriter`] takes the message elements of a
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementOrder {
    FirstToLast,
    LastToFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarType {
    Bool,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    F32,
    F64,
}

impl ScalarType {
    pub fn is_integer(self) -> bool {
        !matches!(self, ScalarType::Bool | ScalarType::F32 | ScalarType::F64)
    }

    pub fn is_float(self) -> bool {
        matches!(self, ScalarType::F32 | ScalarType::F64)
    }

    pub fn number_of_bytes(self) -> usize {
        match self {
            ScalarType::Bool | ScalarType::U8 | ScalarType::I8 => 1,
            ScalarType::U16 | ScalarType::I16 => 2,
            ScalarType::U32 | ScalarType::I32 | ScalarType::F32 => 4,
            ScalarType::U64 | ScalarType::I64 | ScalarType::F64 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScalarValue {
    Bool(bool),
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    U64(u64),
    I64(i64),
    F32(f32),
    F64(f64),
}

impl ScalarValue {
    pub fn scalar_type(self) -> ScalarType {
        match self {
            ScalarValue::Bool(_) => ScalarType::Bool,
            ScalarValue::U8(_) => ScalarType::U8,
            ScalarValue::I8(_) => ScalarType::I8,
            ScalarValue::U16(_) => ScalarType::U16,
            ScalarValue::I16(_) => ScalarType::I16,
            ScalarValue::U32(_) => ScalarType::U32,
            ScalarValue::I32(_) => ScalarType::I32,
            ScalarValue::U64(_) => ScalarType::U64,
            ScalarValue::I64(_) => ScalarType::I64,
            ScalarValue::F32(_) => ScalarType::F32,
            ScalarValue::F64(_) => ScalarType::F64,
        }
    }

    /// Converts the value into the type `target`.
    ///
    /// An integer converts into another integer type and a float into the
    /// other float type. Fails when an integer is outside the range of `target`.
    pub fn convert(self, target: ScalarType) -> Result<Self, OutOfRange> {
        let origin = origin!("ScalarValue::convert");

        if self.scalar_type() == target {
            return Ok(self);
        }
        let converted = match (self, target) {
            (ScalarValue::F32(value), ScalarType::F64) => Some(ScalarValue::F64(value.into())),
            (ScalarValue::F64(value), ScalarType::F32) => Some(ScalarValue::F32(value as f32)),
            (value, target) => ScalarValue::from_i128(value.to_i128(), target),
        };
        match converted {
            Some(value) => Ok(value),
            None => {
                fail!(
                    from origin,
                    with OutOfRange,
                    "The value {:?} is outside the range of {:?}", self, target
                );
            }
        }
    }

    /// Multiplies the integer by `factor` into the type `target`.
    ///
    /// Fails when the product is outside the range of `target`.
    pub fn multiply(self, target: ScalarType, factor: u32) -> Result<Self, OutOfRange> {
        let origin = origin!("ScalarValue::multiply");

        match ScalarValue::from_i128(self.to_i128() * i128::from(factor), target) {
            Some(value) => Ok(value),
            None => {
                fail!(
                    from origin,
                    with OutOfRange,
                    "The value {:?} times {} is outside the range of {:?}", self, factor, target
                );
            }
        }
    }

    /// Divides the integer by `factor`, keeping its type.
    ///
    /// Fails when the integer is not a multiple of `factor`.
    pub fn divide(self, factor: u32) -> Result<Self, NotAMultiple> {
        let origin = origin!("ScalarValue::divide");

        let integer = self.to_i128();
        let factor = i128::from(factor);
        if integer % factor != 0 {
            fail!(
                from origin,
                with NotAMultiple,
                "The value {:?} is not a multiple of {}", self, factor
            );
        }

        Ok(ScalarValue::from_i128(integer / factor, self.scalar_type())
            .expect("a quotient is in the range of its dividend"))
    }

    fn to_i128(self) -> i128 {
        match self {
            ScalarValue::U8(value) => value.into(),
            ScalarValue::I8(value) => value.into(),
            ScalarValue::U16(value) => value.into(),
            ScalarValue::I16(value) => value.into(),
            ScalarValue::U32(value) => value.into(),
            ScalarValue::I32(value) => value.into(),
            ScalarValue::U64(value) => value.into(),
            ScalarValue::I64(value) => value.into(),
            ScalarValue::Bool(_) | ScalarValue::F32(_) | ScalarValue::F64(_) => {
                unreachable!("only an integer converts into an integer")
            }
        }
    }

    fn from_i128(integer: i128, target: ScalarType) -> Option<Self> {
        Some(match target {
            ScalarType::U8 => ScalarValue::U8(integer.try_into().ok()?),
            ScalarType::I8 => ScalarValue::I8(integer.try_into().ok()?),
            ScalarType::U16 => ScalarValue::U16(integer.try_into().ok()?),
            ScalarType::I16 => ScalarValue::I16(integer.try_into().ok()?),
            ScalarType::U32 => ScalarValue::U32(integer.try_into().ok()?),
            ScalarType::I32 => ScalarValue::I32(integer.try_into().ok()?),
            ScalarType::U64 => ScalarValue::U64(integer.try_into().ok()?),
            ScalarType::I64 => ScalarValue::I64(integer.try_into().ok()?),
            ScalarType::Bool | ScalarType::F32 | ScalarType::F64 => {
                unreachable!("an integer only converts into an integer")
            }
        })
    }

    /// The little-endian bytes of the value, followed by zeros.
    pub fn to_le_bytes(self) -> [u8; 8] {
        let mut bytes = [0; 8];
        match self {
            ScalarValue::Bool(value) => bytes[0] = u8::from(value),
            ScalarValue::U8(value) => bytes[0] = value,
            ScalarValue::I8(value) => bytes[..1].copy_from_slice(&value.to_le_bytes()),
            ScalarValue::U16(value) => bytes[..2].copy_from_slice(&value.to_le_bytes()),
            ScalarValue::I16(value) => bytes[..2].copy_from_slice(&value.to_le_bytes()),
            ScalarValue::U32(value) => bytes[..4].copy_from_slice(&value.to_le_bytes()),
            ScalarValue::I32(value) => bytes[..4].copy_from_slice(&value.to_le_bytes()),
            ScalarValue::U64(value) => bytes.copy_from_slice(&value.to_le_bytes()),
            ScalarValue::I64(value) => bytes.copy_from_slice(&value.to_le_bytes()),
            ScalarValue::F32(value) => bytes[..4].copy_from_slice(&value.to_le_bytes()),
            ScalarValue::F64(value) => bytes.copy_from_slice(&value.to_le_bytes()),
        }
        bytes
    }

    /// The value of the type `scalar_type` stored in `byte_order` at the start
    /// of `bytes`.
    pub fn from_bytes(scalar_type: ScalarType, bytes: &[u8], byte_order: ByteOrder) -> Self {
        match byte_order {
            ByteOrder::Little => Self::from_le_bytes(scalar_type, bytes),
            ByteOrder::Big => Self::from_be_bytes(scalar_type, bytes),
        }
    }

    /// The value of the type `scalar_type` stored little-endian at the start
    /// of `bytes`.
    pub fn from_le_bytes(scalar_type: ScalarType, bytes: &[u8]) -> Self {
        macro_rules! from_le_bytes {
            ($ty:ty) => {
                <$ty>::from_le_bytes(
                    bytes[..size_of::<$ty>()]
                        .try_into()
                        .expect("the slice is the size of the scalar"),
                )
            };
        }
        match scalar_type {
            ScalarType::Bool => ScalarValue::Bool(bytes[0] != 0),
            ScalarType::U8 => ScalarValue::U8(bytes[0]),
            ScalarType::I8 => ScalarValue::I8(bytes[0] as i8),
            ScalarType::U16 => ScalarValue::U16(from_le_bytes!(u16)),
            ScalarType::I16 => ScalarValue::I16(from_le_bytes!(i16)),
            ScalarType::U32 => ScalarValue::U32(from_le_bytes!(u32)),
            ScalarType::I32 => ScalarValue::I32(from_le_bytes!(i32)),
            ScalarType::U64 => ScalarValue::U64(from_le_bytes!(u64)),
            ScalarType::I64 => ScalarValue::I64(from_le_bytes!(i64)),
            ScalarType::F32 => ScalarValue::F32(from_le_bytes!(f32)),
            ScalarType::F64 => ScalarValue::F64(from_le_bytes!(f64)),
        }
    }
    /// The value of the type `scalar_type` stored big-endian at the start of
    /// `bytes`.
    pub fn from_be_bytes(scalar_type: ScalarType, bytes: &[u8]) -> Self {
        macro_rules! from_be_bytes {
            ($ty:ty) => {
                <$ty>::from_be_bytes(
                    bytes[..size_of::<$ty>()]
                        .try_into()
                        .expect("the slice is the size of the scalar"),
                )
            };
        }
        match scalar_type {
            ScalarType::Bool => ScalarValue::Bool(bytes[0] != 0),
            ScalarType::U8 => ScalarValue::U8(bytes[0]),
            ScalarType::I8 => ScalarValue::I8(bytes[0] as i8),
            ScalarType::U16 => ScalarValue::U16(from_be_bytes!(u16)),
            ScalarType::I16 => ScalarValue::I16(from_be_bytes!(i16)),
            ScalarType::U32 => ScalarValue::U32(from_be_bytes!(u32)),
            ScalarType::I32 => ScalarValue::I32(from_be_bytes!(i32)),
            ScalarType::U64 => ScalarValue::U64(from_be_bytes!(u64)),
            ScalarType::I64 => ScalarValue::I64(from_be_bytes!(i64)),
            ScalarType::F32 => ScalarValue::F32(from_be_bytes!(f32)),
            ScalarType::F64 => ScalarValue::F64(from_be_bytes!(f64)),
        }
    }
}

/// The elements of a sequence or an array of scalars as they lie in their
/// source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarElements<'a> {
    pub scalar_type: ScalarType,
    pub bytes: &'a [u8],
    pub byte_order: ByteOrder,
}

/// The order of the bytes of a scalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteOrder {
    Little,
    Big,
}

impl ByteOrder {
    #[cfg(target_endian = "little")]
    pub const HOST: ByteOrder = ByteOrder::Little;
    #[cfg(target_endian = "big")]
    pub const HOST: ByteOrder = ByteOrder::Big;
}
