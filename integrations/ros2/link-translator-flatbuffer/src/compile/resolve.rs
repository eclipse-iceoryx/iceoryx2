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

use iceoryx2_bb_flatbuffers::reflection::{self, BaseType, Object};
use iceoryx2_log::{fail, origin};
use r2r_rcl::rosidl_typesupport_introspection_c__MessageMember as MessageMember;

use super::pairing::Pair;
use super::{Refusal, introspection, schema};
use crate::flatbuffer::FieldPlacement;
use crate::model::{Constant, Kind, ScalarType, ScalarValue};
use crate::overlay::Value;
use crate::{cdr, flatbuffer};

/// What a member and the field it is paired with hold together.
pub(super) enum Resolved<'a> {
    /// One value of the model.
    Value {
        kind: Kind,
        member_kind: cdr::MemberKind,
        field_kind: flatbuffer::FieldKind,
    },
    /// A nested message that the table or the struct `object` holds.
    Nested { object: Object<'a> },
    /// A sequence or an array of messages that a vector of the table or the
    /// struct `element` holds.
    Repeated {
        element: Object<'a>,
        /// None for a sequence.
        number_of_elements: Option<u32>,
    },
}

/// Resolves what the member and the field of `pair` hold together.
///
/// Fails when the member and the field do not hold compatible values.
pub(super) fn pair<'a>(
    schema: reflection::Schema<'a>,
    pair: &Pair<'_>,
    placement: FieldPlacement,
) -> Result<Resolved<'a>, Refusal> {
    match placement {
        FieldPlacement::Table(_) => table_field(schema, pair),
        FieldPlacement::Struct { .. } | FieldPlacement::VectorElement { .. } => {
            struct_field(schema, pair)
        }
    }
}

fn table_field<'a>(
    schema: reflection::Schema<'a>,
    pair: &Pair<'_>,
) -> Result<Resolved<'a>, Refusal> {
    let origin = origin!("compile::resolve::table_field");

    let member = pair.member_path.member;
    let field = pair.field_path.field;

    if member.type_id_ == introspection::MESSAGE && member.is_array_ {
        let Some(element) = schema::element_object(schema, field) else {
            fail!(
                from origin,
                with mismatch(member, field),
                "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
            );
        };
        let number_of_elements = if introspection::is_sequence(member) {
            None
        } else {
            Some(member.array_size_ as u32)
        };

        return Ok(Resolved::Repeated {
            element,
            number_of_elements,
        });
    }

    if member.type_id_ == introspection::MESSAGE {
        let Some(object) = schema::object(schema, field) else {
            fail!(
                from origin,
                with mismatch(member, field),
                "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
            );
        };

        return Ok(Resolved::Nested { object });
    }

    value(pair)
}

fn struct_field<'a>(
    schema: reflection::Schema<'a>,
    pair: &Pair<'_>,
) -> Result<Resolved<'a>, Refusal> {
    let origin = origin!("compile::resolve::struct_field");

    let member = pair.member_path.member;
    let field = pair.field_path.field;

    // A struct holds a nested message only as a nested struct.
    if member.type_id_ == introspection::MESSAGE && !member.is_array_ {
        return match schema::object(schema, field) {
            Some(object) if object.is_struct() => Ok(Resolved::Nested { object }),
            _ => {
                fail!(
                    from origin,
                    with mismatch(member, field),
                    "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
                );
            }
        };
    }

    value(pair)
}

fn value<'a>(pair: &Pair<'_>) -> Result<Resolved<'a>, Refusal> {
    let (kind, member_kind, field_kind) = kinds(
        pair.member_path.member,
        pair.field_path.field,
        pair.lossy,
        pair.factor,
    )?;

    Ok(Resolved::Value {
        kind,
        member_kind,
        field_kind,
    })
}

/// The kind of the value in the model, the kind of the member in the CDR
/// layout and the kind of the field in the flatbuffer layout.
///
/// Fails when the member and the field do not hold compatible values.
fn kinds(
    member: &MessageMember,
    field: reflection::Field<'_>,
    lossy: bool,
    factor: Option<u32>,
) -> Result<(Kind, cdr::MemberKind, flatbuffer::FieldKind), Refusal> {
    let origin = origin!("compile::resolve::kinds");

    // Refuse the types that no flatbuffer field carries.
    if matches!(
        member.type_id_,
        introspection::WSTRING | introspection::WCHAR | introspection::LONG_DOUBLE
    ) {
        fail!(
            from origin,
            with Refusal::Unsupported { member: introspection::member_type(member) },
            "A {} member has no flatbuffer field that carries it", introspection::member_type(member)
        );
    }

    // Pair a sequence of scalars with a vector of the same scalar.
    if introspection::is_sequence(member)
        && let Some(member_type) = introspection::scalar_type(member)
    {
        return match schema::element_scalar_type(field) {
            Some(field_type) if scalars_fit(member_type, field_type, lossy) => Ok((
                Kind::ScalarSequence(field_type),
                cdr::MemberKind::ScalarSequence(member_type),
                flatbuffer::FieldKind::ScalarVector(field_type),
            )),
            _ => {
                fail!(
                    from origin,
                    with mismatch(member, field),
                    "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
                );
            }
        };
    }

    // Pair an array of scalars with a vector of the same scalar or with an
    // array of the same scalar and number of elements.
    if introspection::is_array(member)
        && let Some(member_type) = introspection::scalar_type(member)
    {
        let number_of_elements = member.array_size_ as u32;
        let member_kind = cdr::MemberKind::ScalarArray {
            scalar_type: member_type,
            number_of_elements,
        };
        if let Some(field_type) = schema::element_scalar_type(field)
            && scalars_fit(member_type, field_type, lossy)
        {
            let kind = Kind::ScalarArray {
                scalar_type: field_type,
                number_of_elements,
            };
            let field_kind = flatbuffer::FieldKind::ScalarVector(field_type);
            return Ok((kind, member_kind, field_kind));
        }
        return match schema::scalar_array(field) {
            Some((field_type, number_of_field_elements))
                if number_of_field_elements == number_of_elements
                    && scalars_fit(member_type, field_type, lossy) =>
            {
                Ok((
                    Kind::ScalarArray {
                        scalar_type: field_type,
                        number_of_elements,
                    },
                    member_kind,
                    flatbuffer::FieldKind::ScalarArray {
                        scalar_type: field_type,
                        number_of_elements,
                    },
                ))
            }
            _ => {
                fail!(
                    from origin,
                    with mismatch(member, field),
                    "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
                );
            }
        };
    }

    // Pair a sequence or an array of strings with a vector of strings.
    if member.type_id_ == introspection::STRING
        && (introspection::is_sequence(member) || introspection::is_array(member))
    {
        if !schema::is_string_vector(field) {
            fail!(
                from origin,
                with mismatch(member, field),
                "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
            );
        }

        // The model and the CDR distinguish a sequence from an array. The
        // flatbuffer holds both as a vector of strings.
        let (kind, member_kind) = if introspection::is_sequence(member) {
            (Kind::StringSequence, cdr::MemberKind::StringSequence)
        } else {
            let number_of_elements = member.array_size_ as u32;
            (
                Kind::StringArray { number_of_elements },
                cdr::MemberKind::StringArray { number_of_elements },
            )
        };

        return Ok((kind, member_kind, flatbuffer::FieldKind::StringVector));
    }

    if member.is_array_ || member.type_id_ == introspection::MESSAGE {
        fail!(
            from origin,
            with Refusal::Unsupported { member: introspection::member_type(member) },
            "A {} member has no flatbuffer field that carries it", introspection::member_type(member)
        );
    }
    if member.type_id_ == introspection::STRING && field.type_().base_type() == BaseType::String {
        return Ok((
            Kind::String,
            cdr::MemberKind::String,
            flatbuffer::FieldKind::String,
        ));
    }
    match (
        introspection::scalar_type(member),
        schema::scalar_type(field),
    ) {
        (Some(member_type), Some(field_type)) if scalars_fit(member_type, field_type, lossy) => {
            Ok((
                Kind::Scalar(field_type),
                match factor {
                    Some(factor) => cdr::MemberKind::ScaledScalar {
                        scalar_type: member_type,
                        factor,
                    },
                    None => cdr::MemberKind::Scalar(member_type),
                },
                flatbuffer::FieldKind::Scalar {
                    scalar_type: field_type,
                    default: schema::default_value(field, field_type),
                },
            ))
        }
        _ => {
            fail!(
                from origin,
                with Refusal::Mismatch { member: introspection::member_type(member), field: schema::field_type(field) },
                "A {} member does not pair with a {} field", introspection::member_type(member), schema::field_type(field)
            );
        }
    }
}

/// Whether a member of `member_type` fits a field of `field_type`.
///
/// The types have to be the same. A lossy pair also accepts two integer types
/// or the two float types.
fn scalars_fit(member_type: ScalarType, field_type: ScalarType, lossy: bool) -> bool {
    member_type == field_type
        || (lossy
            && ((member_type.is_integer() && field_type.is_integer())
                || (member_type.is_float() && field_type.is_float())))
}

fn mismatch(member: &MessageMember, field: reflection::Field<'_>) -> Refusal {
    Refusal::Mismatch {
        member: introspection::member_type(member),
        field: schema::field_type(field),
    }
}

pub(super) fn member_constant(member: &MessageMember, value: &Value) -> Result<Constant, Refusal> {
    let origin = origin!("compile::resolve::member_constant");

    let constant = match (member.type_id_, value) {
        _ if member.is_array_ => None,
        (introspection::STRING, Value::String(string)) => Some(Constant::String(string.clone())),
        _ => introspection::scalar_type(member)
            .and_then(|scalar_type| scalar_constant(scalar_type, value))
            .map(Constant::Scalar),
    };
    let Some(constant) = constant else {
        fail!(
            from origin,
            with Refusal::ConstantMismatch,
            "The constant {:?} is not a value of a {} member", value, introspection::member_type(member)
        );
    };

    Ok(constant)
}

pub(super) fn field_constant(
    field: reflection::Field<'_>,
    value: &Value,
) -> Result<Constant, Refusal> {
    let origin = origin!("compile::resolve::field_constant");

    let constant = match (field.type_().base_type(), value) {
        (BaseType::String, Value::String(string)) => Some(Constant::String(string.clone())),
        _ => schema::scalar_type(field)
            .and_then(|scalar_type| scalar_constant(scalar_type, value))
            .map(Constant::Scalar),
    };
    let Some(constant) = constant else {
        fail!(
            from origin,
            with Refusal::ConstantMismatch,
            "The constant {:?} is not a value of a {} field", value, schema::field_type(field)
        );
    };

    Ok(constant)
}

/// The constant `value` as a value of `scalar_type`.
///
/// Returns None when the type cannot represent the value.
fn scalar_constant(scalar_type: ScalarType, value: &Value) -> Option<ScalarValue> {
    match (scalar_type, value) {
        (ScalarType::Bool, Value::Bool(value)) => Some(ScalarValue::Bool(*value)),
        (ScalarType::F32, Value::Float(value)) => Some(ScalarValue::F32(*value as f32)),
        (ScalarType::F64, Value::Float(value)) => Some(ScalarValue::F64(*value)),
        (ScalarType::F32, Value::Integer(value)) => Some(ScalarValue::F32(*value as f32)),
        (ScalarType::F64, Value::Integer(value)) => Some(ScalarValue::F64(*value as f64)),
        (scalar_type, Value::Integer(value)) if scalar_type.is_integer() => {
            ScalarValue::I64(*value).convert(scalar_type).ok()
        }
        _ => None,
    }
}
