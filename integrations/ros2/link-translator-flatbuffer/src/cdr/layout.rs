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

use crate::model::{Constant, ConstantIndex, ModelIndex, ScalarType, ValueIndex};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Layout {
    /// By value index.
    pub members: Vec<MemberEntry>,
    /// By constant index.
    pub constants: Vec<Constant>,
    /// By order in CDR bytes.
    pub order: Vec<OrderEntry>,
    /// By model index.
    pub repeated: Vec<Layout>,
}

impl Layout {
    pub fn member(&self, index: ValueIndex) -> &MemberEntry {
        &self.members[usize::from(index.0)]
    }

    pub fn constant(&self, index: ConstantIndex) -> &Constant {
        &self.constants[usize::from(index.0)]
    }

    pub fn repeated(&self, index: ModelIndex) -> &Layout {
        &self.repeated[usize::from(index.0)]
    }

    /// Adds `constant` as the next member in the CDR bytes.
    pub(crate) fn add_constant(&mut self, constant: Constant) {
        self.constants.push(constant);
        self.order.push(OrderEntry::Constant(ConstantIndex(
            (self.constants.len() - 1) as u16,
        )));
    }
}

/// CDR is flat with no value scopes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderEntry {
    Value(ValueIndex),
    Constant(ConstantIndex),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberEntry {
    pub kind: MemberKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    Scalar(ScalarType),
    ScaledScalar {
        scalar_type: ScalarType,
        factor: u32,
    },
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
