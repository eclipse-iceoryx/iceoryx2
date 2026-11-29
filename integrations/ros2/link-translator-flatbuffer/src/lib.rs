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

//! A translator between flatbuffer payloads and ROS 2 messages.
//!
//! The translator reads the schema of the payload and the introspection
//! typesupport of the message to compile information required to
//! translate between the two. This operation only needs to be done once for
//! a paired schema and message.
//!
//! Unless an [overlay](#overlays) is provided, the translator
//! assumes that the flatbuffer and ROS 2 message have equivalent names and
//! structure:
//!
//! * The root type of a flatbuffer schema must be the message type with dots
//!   for slashes. e.g.
//!   `sensor_msgs.msg.JointState` vs. `sensor_msgs/msg/JointState`
//! * Message members must have the same name as flatbuffer fields.
//! * Flatbuffer vectors and arrays are associated with sequences and arrays.
//! * Flatbuffer tables and structs are associated with nested messages.
//!
//! The binary schema is found by searching the path matching the message
//! type e.g. `sensor_msgs/msg/JointState` is first searched for at
//! `SCHEMA_PATH/sensor_msgs/msg/joint_state.bfbs`, where `SCHEMA_PATH` is a
//! path that the translator is configured with.
//!
//! # Models and Layouts
//!
//! The information that the translator compiles is:
//!
//! * A [`model::Model`] of the values contained in the message
//! * A [`cdr::Layout`] describing how the values are organized in CDR bytes
//! * A [`flatbuffer::Layout`] describing how the values are organized in a
//!   flatbuffer
//!
//! The value [`model::Model`] assigns an index to each value. These indexes
//! are used to organize the values within each layout.
//!
//! For the `std_msgs/msg/Header` message with a matching schema, the
//! compilation yields the following:
//!
//! ```text
//! std_msgs/msg/Header                  table Header
//! ├─ stamp                             ├─ stamp     struct Time, slot 4
//! │  ├─ sec       int32                │  ├─ sec       offset 0
//! │  └─ nanosec   uint32               │  └─ nanosec   offset 4
//! └─ frame_id     string               └─ frame_id  slot 6
//!
//!                       compile
//!                          │
//!      ┌───────────────────┼───────────────────┐
//! cdr::Layout             Model               flatbuffer::Layout
//! members                 values              fields
//! 0  Scalar(I32)  ── 0 ── Scalar(I32) ── 0 ── struct in slot 4, offset 0
//! 1  Scalar(U32)  ── 1 ── Scalar(U32) ── 1 ── struct in slot 4, offset 4
//! 2  String       ── 2 ── String      ── 2 ── table 0, slot 6
//!
//! order [0, 1, 2]                             tables  [root]
//!                                             structs [slot 4, values 0 and 1]
//! ```
//!
//! * Structural information is only described in the layouts for each
//!   supported format. The value model only describes the values that are
//!   present.
//!     * The [`flatbuffer::Layout`] describes the nesting of the `sec` and
//!       `nanosec` values within the struct `stamp`
//!     * The [`cdr::Layout`] describes the order the values appear in the
//!       CDR.
//!
//! # Sequences of Messages
//!
//! A sequence or an array of messages is described by a nested value model
//! within the model it is contained in. This single model is referred to when
//! describing the layout of its elements within the overall layout.
//!
//! For `geometry_msgs/msg/Polygon`:
//!
//! ```text
//! geometry_msgs/msg/Polygon            table Polygon
//! └─ points   Point32[]                └─ points   [Point32], slot 4
//!    ├─ x  float32                        ├─ x  offset 0
//!    ├─ y  float32                        ├─ y  offset 4
//!    └─ z  float32                        └─ z  offset 8
//!
//! cdr::Layout                   Model                      flatbuffer::Layout
//! members                       values                     fields
//! 0  MessageSequence(0) ── 0 ── MessageSequence(0) ── 0 ── StructVector(0)
//!                                                          table 0, slot 4
//!
//! layout of model 0             model 0                    layout of model 0
//! 0  Scalar(F32)        ── 0 ── Scalar(F32)        ── 0 ── element, offset 0
//! 1  Scalar(F32)        ── 1 ── Scalar(F32)        ── 1 ── element, offset 4
//! 2  Scalar(F32)        ── 2 ── Scalar(F32)        ── 2 ── element, offset 8
//!                                                          root is a struct
//! ```
//!
//! A flatbuffer may differ in the layout of a sequence depending on its
//! schema. A sequence may be represented as a vector of tables or a
//! vector of structs.
//!
//! # Transcoding
//!
//! Reading and writing values described by the value model is abstracted
//! behind a [`model::MessageView`] and [`model::MessageWriter`] that locate
//! the values by their [`model::ValueIndex`] in the model. These
//! are implemented for both the CDR and flatbuffer representations as
//! their corresponding readers and writers.
//!
//! The transcode operation reads each value in-place within one representation
//! and writes it directly to the other:
//!
//! ```text
//! CDR        ─► cdr::Reader        ─► transcode ─► flatbuffer::Writer
//! flatbuffer ─► flatbuffer::Reader ─► transcode ─► cdr::Writer
//! ```
//!
//! # Overlays
//!
//! An overlay describes differences between a table and a message that should
//! be accommodated in the translation. The overlay names the table and the
//! (nested) message it should be applied to. A message and a table can each
//! have at most one overlay.
//! The format is described at [`overlay::config::Config`].
//!
//! * The names of paired messages and tables can be specified.
//! * The names of paired members and fields can be specified.
//! * A lossy conversion between integer types, or between float types, can be
//!   allowed.
//! * Integer values can be scaled by a specified factor, such that the member
//!   holds the value of the field multiplied by the factor.
//! * A constant can be specified for a member or field that has nothing to
//!   pair with in the other representation.
//!
//! For `builtin_interfaces/msg/Time` against a table with an unsigned `sec`
//! and a renamed `nanosec`:
//!
//! ```toml
//! [[overlay]]
//! ros2 = "builtin_interfaces/msg/Time"
//! flatbuffer = "builtin_interfaces.msg.Time"
//! pairs = [
//!     { ros2 = "sec", flatbuffer = "sec", lossy = true },
//!     { ros2 = "nanosec", flatbuffer = "nsec" },
//! ]
//! ```
//!
//! The overlay compiles to:
//!
//! ```text
//! builtin_interfaces/msg/Time          table Time
//! ├─ sec       int32    lossy          ├─ sec    uint32, slot 4
//! └─ nanosec   uint32   as nsec        └─ nsec   uint32, slot 6
//!
//! cdr::Layout             Model               flatbuffer::Layout
//! members                 values              fields
//! 0  Scalar(I32)  ── 0 ── Scalar(U32) ── 0 ── table 0, slot 4
//! 1  Scalar(U32)  ── 1 ── Scalar(U32) ── 1 ── table 0, slot 6
//! ```
//!
//! # Compiling
//!
//! Compiling a message takes four steps for each of its members.
//!
//! * Pair a member with a field resolved with any provided overlay.
//! * Place the field in the slot of a table or at an offset of a struct.
//! * Resolve the pair into one value, a nested message or a repeated message.
//!   A pair whose types do not fit is refused.
//! * Build the result into the model and the two layouts. A nested message is
//!   compiled into the same model, a repeated message into a separate one.

pub mod cdr;
mod compile;
pub mod flatbuffer;
pub mod model;
pub mod overlay;
mod transcode;
mod transcoder;
mod translator;
mod validation;

pub use compile::{CompileError, Compiled, Refusal, compile};
pub use overlay::Overlays;
pub use transcode::{FormatError, cdr_to_flatbuffer, flatbuffer_to_cdr};
pub use transcoder::{DecodeError, EncodeError, FlatbufferTranscoder, TranscodeFailure};
pub use translator::{FlatbufferTranslator, TranslationError};
pub use validation::{TypeMismatch, type_mismatches};
