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

use flatbuffers::{Allocator, FlatBufferBuilder};
use iceoryx2_integrations_ros2_link_adapter::cdr::writer;
use iceoryx2_link_backend::wire::region::ForwardRegion;
use iceoryx2_log::{fail, origin};

use crate::model::{
    ElementOrder, Kind, MessageElements, MessageView, MessageWriter, Model, Step, ValueIndex,
};
use crate::{Compiled, cdr, flatbuffer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatError<R, W> {
    /// A value cannot be read from the format of the source.
    Read(R),
    /// A value cannot be written in the format of the destination.
    Write(W),
}

impl<R: core::fmt::Debug, W: core::fmt::Debug> core::fmt::Display for FormatError<R, W> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "FormatError::{self:?}")
    }
}

impl<R: core::fmt::Debug, W: core::fmt::Debug> core::error::Error for FormatError<R, W> {}

/// Transcodes `flatbuffer` into the CDR of the message of `compiled`, written
/// by `writer`.
///
/// Fails when the flatbuffer holds no root offset or the CDR cannot be
/// written.
pub fn flatbuffer_to_cdr<R: ForwardRegion>(
    compiled: &Compiled,
    flatbuffer: &[u8],
    writer: &mut writer::Writer<R>,
) -> Result<(), FormatError<flatbuffer::ReadError, cdr::WriteError>> {
    let origin = origin!("flatbuffer_to_cdr");

    let reader = match flatbuffer::Reader::new(&compiled.flatbuffer, flatbuffer) {
        Ok(reader) => reader,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to read the flatbuffer of {} bytes", flatbuffer.len()
            );
        }
    };
    let mut writer = cdr::Writer::new(&compiled.cdr, writer);

    match transcode(&compiled.model, &reader, &mut writer) {
        Ok(()) => Ok(()),
        Err(FormatError::Read(never)) => match never {},
        Err(FormatError::Write(error)) => {
            fail!(
                from origin,
                with FormatError::Write(error),
                "Unable to write the values of the flatbuffer as CDR"
            );
        }
    }
}

/// Transcodes `cdr` of the message of `compiled` into a flatbuffer built by
/// `builder`.
///
/// Fails when the CDR does not hold the message.
pub fn cdr_to_flatbuffer<A: Allocator>(
    compiled: &Compiled,
    cdr: &[u8],
    builder: &mut FlatBufferBuilder<'_, A>,
) -> Result<(), FormatError<cdr::ReadError, flatbuffer::WriteError>> {
    let origin = origin!("cdr_to_flatbuffer");

    let location = match cdr::locate(&compiled.cdr, cdr) {
        Ok(location) => location,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to locate the values in the CDR of {} bytes", cdr.len()
            );
        }
    };

    let reader = location.reader();
    let mut writer = flatbuffer::Writer::new(&compiled.flatbuffer, builder);

    fail!(
        from origin,
        when transcode(&compiled.model, &reader, &mut writer),
        "Unable to write the values of the CDR into the flatbuffer"
    );

    Ok(())
}

/// Transcodes the message of `model` from `view` into `writer`.
///
/// The values are read in the order of the plan of the writer. Fails when a
/// value cannot be read from the view or written by the writer.
fn transcode<V: MessageView, W: MessageWriter>(
    model: &Model,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode");

    for step in writer.plan() {
        match step {
            Step::Value(index) => {
                fail!(
                    from origin,
                    when transcode_value(model, index, view, writer),
                    "Unable to transcode the value {}", index.0
                );
            }
            Step::Constant(index) => {
                if let Err(error) = writer.write_constant(index) {
                    fail!(
                        from origin,
                        with FormatError::Write(error),
                        "Unable to write the constant {}", index.0
                    );
                }
            }
            Step::Open(scope) => {
                if let Err(error) = writer.open_scope(scope) {
                    fail!(
                        from origin,
                        with FormatError::Write(error),
                        "Unable to open a scope of the writer"
                    );
                }
            }
            Step::Close(scope) => {
                if let Err(error) = writer.close_scope(scope) {
                    fail!(
                        from origin,
                        with FormatError::Write(error),
                        "Unable to close a scope of the writer"
                    );
                }
            }
        }
    }

    Ok(())
}

fn transcode_value<V: MessageView, W: MessageWriter>(
    model: &Model,
    index: ValueIndex,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode_value");

    match model.value(index) {
        Kind::Scalar(_) => {
            fail!(
                from origin,
                when transcode_scalar(index, view, writer),
                "Unable to transcode the scalar value {}", index.0
            );
        }
        Kind::String => {
            fail!(
                from origin,
                when transcode_string(index, view, writer),
                "Unable to transcode the string value {}", index.0
            );
        }
        Kind::ScalarSequence(_) | Kind::ScalarArray { .. } => {
            fail!(
                from origin,
                when transcode_scalar_elements(index, view, writer),
                "Unable to transcode the scalar elements of the value {}", index.0
            );
        }
        Kind::StringSequence | Kind::StringArray { .. } => {
            fail!(
                from origin,
                when transcode_string_elements(index, view, writer),
                "Unable to transcode the string elements of the value {}", index.0
            );
        }
        Kind::MessageSequence(element) | Kind::MessageArray { model: element, .. } => {
            fail!(
                from origin,
                when transcode_message_elements(model.repeated(element), index, view, writer),
                "Unable to transcode the message elements of the value {}", index.0
            );
        }
    }

    Ok(())
}

fn transcode_scalar<V: MessageView, W: MessageWriter>(
    index: ValueIndex,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode_scalar");

    let value = match view.read_scalar(index) {
        Ok(value) => value,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to read the scalar value {}", index.0
            );
        }
    };
    if let Err(error) = writer.write_scalar(index, value) {
        fail!(
            from origin,
            with FormatError::Write(error),
            "Unable to write the scalar value {}", index.0
        );
    }

    Ok(())
}

fn transcode_string<V: MessageView, W: MessageWriter>(
    index: ValueIndex,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode_string");

    let bytes = match view.read_string(index) {
        Ok(bytes) => bytes,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to read the string value {}", index.0
            );
        }
    };
    if let Err(error) = writer.write_string(index, bytes) {
        fail!(
            from origin,
            with FormatError::Write(error),
            "Unable to write the string value {}", index.0
        );
    }

    Ok(())
}

fn transcode_scalar_elements<V: MessageView, W: MessageWriter>(
    index: ValueIndex,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode_scalar_elements");

    let elements = match view.read_scalar_elements(index) {
        Ok(elements) => elements,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to read the scalar elements of the value {}", index.0
            );
        }
    };
    if let Err(error) = writer.write_scalar_elements(index, elements) {
        fail!(
            from origin,
            with FormatError::Write(error),
            "Unable to write the scalar elements of the value {}", index.0
        );
    }

    Ok(())
}

fn transcode_string_elements<V: MessageView, W: MessageWriter>(
    index: ValueIndex,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode_string_elements");

    let elements = match view.read_string_elements(index) {
        Ok(elements) => elements,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to read the string elements of the value {}", index.0
            );
        }
    };

    let number_of_elements = elements.len();

    if let Err(error) = writer.begin_string_elements(index, number_of_elements) {
        fail!(
            from origin,
            with FormatError::Write(error),
            "Unable to start the string elements of the value {}", index.0
        );
    }
    for element in elements {
        let bytes = match element {
            Ok(bytes) => bytes,
            Err(error) => {
                fail!(
                    from origin,
                    with FormatError::Read(error),
                    "Unable to read a string element of the value {}", index.0
                );
            }
        };
        if let Err(error) = writer.write_string_element(bytes) {
            fail!(
                from origin,
                with FormatError::Write(error),
                "Unable to write a string element of the value {}", index.0
            );
        }
    }
    if let Err(error) = writer.end_string_elements(index, number_of_elements) {
        fail!(
            from origin,
            with FormatError::Write(error),
            "Unable to end the string elements of the value {}", index.0
        );
    }

    Ok(())
}

/// Transcodes the message elements of the value at `index`, each a message of
/// `model`.
fn transcode_message_elements<V: MessageView, W: MessageWriter>(
    model: &Model,
    index: ValueIndex,
    view: &V,
    writer: &mut W,
) -> Result<(), FormatError<V::Error, W::Error>> {
    let origin = origin!("transcode_message_elements");

    let elements = match view.read_message_elements(index) {
        Ok(elements) => elements,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Read(error),
                "Unable to read the message elements of the value {}", index.0
            );
        }
    };
    let number_of_elements = elements.number_of_elements();

    let order = match writer.begin_message_elements(index, number_of_elements) {
        Ok(order) => order,
        Err(error) => {
            fail!(
                from origin,
                with FormatError::Write(error),
                "Unable to start the message elements of the value {}", index.0
            );
        }
    };
    for step in 0..number_of_elements {
        let position = match order {
            ElementOrder::FirstToLast => step,
            ElementOrder::LastToFirst => number_of_elements - 1 - step,
        };
        fail!(
            from origin,
            when transcode(model, &elements.element(position), &mut writer.message_element_writer(index)),
            "Unable to transcode the message element {} of the value {}", position, index.0
        );
    }
    if let Err(error) = writer.end_message_elements(index, number_of_elements) {
        fail!(
            from origin,
            with FormatError::Write(error),
            "Unable to end the message elements of the value {}", index.0
        );
    }

    Ok(())
}
