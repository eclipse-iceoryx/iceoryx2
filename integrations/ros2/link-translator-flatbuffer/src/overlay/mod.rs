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

pub mod config;

use std::collections::HashSet;

use iceoryx2_log::{fail, origin};

use config::{Config, Pair};

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum CreationError {
    /// A constant names both a member and a field.
    AmbiguousConstant,
    /// A constant names neither a member nor a field.
    UnassignedConstant,
    /// A pair has a factor of zero.
    ZeroFactor,
    /// A member or a field is named twice in one overlay.
    DuplicatePath,
    /// A message or a table is named by two overlays.
    DuplicateOverlay,
}

impl core::fmt::Display for CreationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "CreationError::{self:?}")
    }
}

impl core::error::Error for CreationError {}

/// An overlay over the pairing of a flatbuffer schema and a ROS typesupport.
///
/// The changes described override the default behavior when translating
/// between the two.
#[derive(Debug, Clone)]
pub struct Overlay {
    ros2: String,
    flatbuffer: String,
    pairs: Vec<Pair>,
    member_constants: Vec<MemberConstant>,
    field_constants: Vec<FieldConstant>,
}

#[derive(Debug, Clone)]
struct MemberConstant {
    member: String,
    value: Value,
}

#[derive(Debug, Clone)]
struct FieldConstant {
    field: String,
    value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
}

impl From<config::Value> for Value {
    fn from(value: config::Value) -> Self {
        match value {
            config::Value::Bool(value) => Value::Bool(value),
            config::Value::Integer(value) => Value::Integer(value),
            config::Value::Float(value) => Value::Float(value),
            config::Value::String(value) => Value::String(value),
        }
    }
}

static EMPTY: Overlay = Overlay {
    ros2: String::new(),
    flatbuffer: String::new(),
    pairs: Vec::new(),
    member_constants: Vec::new(),
    field_constants: Vec::new(),
};

impl Overlay {
    /// The overlay that changes nothing.
    pub fn empty() -> &'static Overlay {
        &EMPTY
    }

    /// The field the member `name` pairs with.
    ///
    /// Returns None if there is no paired field for the specified member.
    pub fn field(&self, member: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|pair| pair.ros2 == member)
            .map(|pair| pair.flatbuffer.as_str())
    }

    /// Whether a lossy conversion is permitted for the member `name`.
    pub fn lossy(&self, name: &str) -> bool {
        self.pairs
            .iter()
            .any(|pair| pair.ros2 == name && pair.lossy)
    }

    /// The factor the member `name` is scaled by if it has one.
    pub fn factor(&self, name: &str) -> Option<u32> {
        self.pairs
            .iter()
            .find(|pair| pair.ros2 == name)
            .and_then(|pair| pair.factor)
    }

    /// Whether a path of the overlay goes through the member `name`.
    pub fn has_path_through(&self, name: &str) -> bool {
        self.members().any(|member| {
            member
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with('.'))
        })
    }

    /// The constant of the member `name` if it has one.
    pub fn member_constant(&self, name: &str) -> Option<&Value> {
        self.member_constants
            .iter()
            .find(|constant| constant.member == name)
            .map(|constant| &constant.value)
    }

    /// The constant of the field `name` if it has one.
    pub fn field_constant(&self, name: &str) -> Option<&Value> {
        self.field_constants
            .iter()
            .find(|constant| constant.field == name)
            .map(|constant| &constant.value)
    }

    /// The fields the overlay makes constant.
    pub fn constant_fields(&self) -> impl Iterator<Item = &str> {
        self.field_constants
            .iter()
            .map(|constant| constant.field.as_str())
    }

    /// The members the overlay pairs or makes constant.
    pub fn members(&self) -> impl Iterator<Item = &str> {
        let paired = self.pairs.iter().map(|pair| pair.ros2.as_str());
        let constant = self
            .member_constants
            .iter()
            .map(|constant| constant.member.as_str());
        paired.chain(constant)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Overlays {
    overlays: Vec<Overlay>,
}

impl Overlays {
    /// Creates the overlays from `config`.
    ///
    /// Fails when an overlay contradicts itself or another overlay.
    pub fn new(config: Config) -> Result<Self, CreationError> {
        let origin = origin!("Overlays::new");
        let mut overlays: Vec<Overlay> = Vec::with_capacity(config.overlays.len());

        for overlay in config.overlays {
            fail!(
                from origin,
                when validate(&overlay),
                "Failed to create the overlays"
            );

            if overlays
                .iter()
                .any(|other| other.ros2 == overlay.ros2 || other.flatbuffer == overlay.flatbuffer)
            {
                fail!(
                    from origin,
                    with CreationError::DuplicateOverlay,
                    "The message '{}' or the table '{}' has two overlays", overlay.ros2, overlay.flatbuffer
                );
            }

            let mut member_constants = Vec::new();
            let mut field_constants = Vec::new();
            for constant in overlay.constants {
                let value = constant.value.into();
                if let Some(member) = constant.ros2 {
                    member_constants.push(MemberConstant { member, value });
                } else if let Some(field) = constant.flatbuffer {
                    field_constants.push(FieldConstant { field, value });
                }
            }
            overlays.push(Overlay {
                ros2: overlay.ros2,
                flatbuffer: overlay.flatbuffer,
                pairs: overlay.pairs,
                member_constants,
                field_constants,
            });
        }

        Ok(Self { overlays })
    }

    /// The ROS 2 message the table `flatbuffer` is overlaid with.
    pub fn ros2(&self, flatbuffer: &str) -> Option<&str> {
        self.overlays
            .iter()
            .find(|overlay| overlay.flatbuffer == flatbuffer)
            .map(|overlay| overlay.ros2.as_str())
    }

    /// The table the ROS 2 message `ros2` is overlaid with.
    pub fn flatbuffer(&self, ros2: &str) -> Option<&str> {
        self.overlays
            .iter()
            .find(|overlay| overlay.ros2 == ros2)
            .map(|overlay| overlay.flatbuffer.as_str())
    }

    /// The overlay of the ROS 2 message `ros2` and the table `flatbuffer`.
    pub fn get(&self, ros2: &str, flatbuffer: &str) -> Option<&Overlay> {
        self.overlays
            .iter()
            .find(|overlay| overlay.ros2 == ros2 && overlay.flatbuffer == flatbuffer)
    }
}

fn validate(overlay: &config::Overlay) -> Result<(), CreationError> {
    let origin = origin!("Overlays::new");
    let msg = format!("The overlay of '{}' is invalid", overlay.ros2);

    let mut members: HashSet<&str> = HashSet::new();
    let mut fields: HashSet<&str> = HashSet::new();

    for pair in &overlay.pairs {
        if pair.factor == Some(0) {
            fail!(
                from origin,
                with CreationError::ZeroFactor,
                "{msg} since the pair of '{}' has the factor 0", pair.ros2
            );
        }
        if !members.insert(&pair.ros2) {
            fail!(
                from origin,
                with CreationError::DuplicatePath,
                "{msg} since '{}' appears twice", pair.ros2
            );
        }
        if !fields.insert(&pair.flatbuffer) {
            fail!(
                from origin,
                with CreationError::DuplicatePath,
                "{msg} since '{}' appears twice", pair.flatbuffer
            );
        }
    }

    for constant in &overlay.constants {
        match (&constant.ros2, &constant.flatbuffer) {
            (Some(ros2), Some(flatbuffer)) => {
                fail!(
                    from origin,
                    with CreationError::AmbiguousConstant,
                    "{msg} since the constant {:?} names the member '{ros2}' and the field '{flatbuffer}'", constant.value
                );
            }
            (None, None) => {
                fail!(
                    from origin,
                    with CreationError::UnassignedConstant,
                    "{msg} since the constant {:?} names neither a member nor a field", constant.value
                );
            }
            (Some(member), None) if !members.insert(member) => {
                fail!(
                    from origin,
                    with CreationError::DuplicatePath,
                    "{msg} since '{member}' appears twice"
                );
            }
            (None, Some(field)) if !fields.insert(field) => {
                fail!(
                    from origin,
                    with CreationError::DuplicatePath,
                    "{msg} since '{field}' appears twice"
                );
            }
            _ => {}
        }
    }

    Ok(())
}
