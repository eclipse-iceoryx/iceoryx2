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

use core::convert::Infallible;
use std::sync::{Arc, Mutex};

use iceoryx2::service::static_config::message_type_details::{TypeDetail, TypeVariant};
use iceoryx2_integrations_ros2_interop::RosHeader;
use iceoryx2_link_adapter::{
    LocalTypes, NoTranscoder, SampleBytesRef, SampleShape, SampleTranscoders, TranscodeError,
    Transcoder, Translator,
};
use iceoryx2_link_backend::service_description::{SampleTypes, TypeDescription, TypeIdentifier};
use iceoryx2_link_backend::wire::region::{ForwardRegion, Region};
use iceoryx2_log::{fail, origin};

use crate::adapter::RmwZenohAdapter;
use crate::codec::TypeName;
use crate::endpoint_description::MessageType;
use crate::graph::Graph;

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
pub enum MirroredHeader {
    #[default]
    None,
    RosHeader,
}

impl MirroredHeader {
    pub fn of(types: &SampleTypes) -> Result<Self, TranslationError> {
        let origin = origin!("MirroredHeader::of");

        if types.user_header == TypeDescription::from(&RosHeader::type_detail()) {
            Ok(MirroredHeader::RosHeader)
        } else if types.user_header.size == 0 {
            Ok(MirroredHeader::None)
        } else {
            fail!(
                from origin,
                with TranslationError::UnsupportedHeader,
                "Header '{}' is not the RosHeader, rmw_zenoh cannot fill it", types.user_header.identifier.type_name()
            );
        }
    }

    pub fn type_description(self) -> TypeDescription {
        match self {
            MirroredHeader::None => {
                TypeDescription::from(&TypeDetail::new::<()>(TypeVariant::FixedSize))
            }
            MirroredHeader::RosHeader => TypeDescription::from(&RosHeader::type_detail()),
        }
    }
}

/// The header transcoder of a service without a user header. Both
/// directions transcode to nothing.
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
pub struct EmptyHeader;

impl<'a> Transcoder<SampleBytesRef<'a>> for EmptyHeader {
    type Error = Infallible;

    fn encode<R: Region>(
        &self,
        _: SampleBytesRef<'a>,
        into: &mut R,
    ) -> Result<(), TranscodeError<Self::Error>> {
        let origin = origin!("EmptyHeader::encode");

        empty_header(origin, into)
    }

    fn decode<R: Region>(
        &self,
        _: SampleBytesRef<'a>,
        into: &mut R,
    ) -> Result<(), TranscodeError<Self::Error>> {
        let origin = origin!("EmptyHeader::decode");

        empty_header(origin, into)
    }
}

fn empty_header<R: Region>(origin: &str, into: &mut R) -> Result<(), TranscodeError<Infallible>> {
    let mut region = into.forward();
    fail!(
        from origin,
        when region.resize(0),
        to TranscodeError<Infallible>,
        "The header region rejected a length of 0"
    );
    Ok(())
}

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum TranslationError {
    LayoutMismatch,
    InvalidTypeName,
    UnsupportedHeader,
    UnknownTypeHash,
    Graph,
}

impl core::fmt::Display for TranslationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "TranslationError::{self:?}")
    }
}

impl core::error::Error for TranslationError {}

/// The translator for services whose payload is the CDR bytes of a ROS 2
/// message.
///
/// The payload type must be a byte slice whose type name is the ROS 2
/// message type, e.g. `std_msgs/msg/String`. The type hash of a local
/// service's topic is taken from an endpoint of the same type the adapter
/// discovered, and that of a request or response from an endpoint of its
/// service type.
#[derive(Debug, Clone)]
pub struct PassthroughTranslator {
    header: MirroredHeader,
    graph: Arc<Mutex<Graph>>,
}

impl PassthroughTranslator {
    pub fn new(adapter: &RmwZenohAdapter, header: MirroredHeader) -> Self {
        Self {
            header,
            graph: Arc::clone(&adapter.graph),
        }
    }
}

impl Translator<SampleShape> for PassthroughTranslator {
    type RemoteTypes = MessageType;
    type Transcoders = SampleTranscoders<EmptyHeader, NoTranscoder>;
    type Error = TranslationError;

    fn local(&self, remote: &MessageType) -> Result<LocalTypes<SampleShape>, TranslationError> {
        Ok(SampleTypes {
            payload: cdr_payload_type(&remote.type_name),
            user_header: self.header.type_description(),
        })
    }

    fn remote(&self, local: &LocalTypes<SampleShape>) -> Result<MessageType, TranslationError> {
        let origin = origin!("PassthroughTranslator::remote");

        let TypeIdentifier::Name(payload_name) = &local.payload.identifier else {
            fail!(
                from origin,
                with TranslationError::InvalidTypeName,
                "Payload '{}' is not named after a ROS 2 type", local.payload.identifier.type_name()
            );
        };
        let type_name = fail!(
            from origin,
            when TypeName::from_ros(payload_name),
            with TranslationError::InvalidTypeName,
            "Payload type '{}' is not a ROS 2 type name", payload_name
        );
        if local.payload != cdr_payload_type(payload_name) {
            fail!(
                from origin,
                with TranslationError::LayoutMismatch,
                "Payload '{}' ({:?}, {} bytes, align {}) is not the byte slice carrying the CDR of ROS 2 type '{}'",
                payload_name, local.payload.variant, local.payload.size, local.payload.alignment, payload_name
            );
        }

        let rmw_type_name = type_name.service().unwrap_or(type_name).rmw();
        let type_hash = fail!(
            from origin,
            when self.graph.lock(),
            with TranslationError::Graph,
            "Failed to lock the poisoned graph"
        )
        .type_hash(&rmw_type_name)
        .map(str::to_string);
        let Some(type_hash) = type_hash else {
            fail!(
                from origin,
                with TranslationError::UnknownTypeHash,
                "No discovered endpoint has the type '{}', its type hash is unknown", payload_name
            );
        };

        Ok(MessageType {
            type_name: payload_name.clone(),
            type_hash,
        })
    }

    fn transcoders(
        &self,
        local: &LocalTypes<SampleShape>,
        remote: &MessageType,
    ) -> Result<Self::Transcoders, TranslationError> {
        let origin = origin!("PassthroughTranslator::transcoders");

        if local.payload != cdr_payload_type(&remote.type_name) {
            fail!(
                from origin,
                with TranslationError::LayoutMismatch,
                "Payload '{}' is not the byte slice carrying the CDR of ROS 2 type '{}'",
                local.payload.identifier.type_name(), remote.type_name
            );
        }

        let header = fail!(
            from origin,
            when MirroredHeader::of(local),
            "Header '{}' is not the RosHeader, rmw_zenoh cannot fill it", local.user_header.identifier.type_name()
        );

        Ok(match header {
            MirroredHeader::RosHeader => SampleTranscoders::TranscodeNone,
            MirroredHeader::None => SampleTranscoders::TranscodeHeader(EmptyHeader),
        })
    }
}

fn cdr_payload_type(type_name: &str) -> TypeDescription {
    TypeDescription {
        variant: TypeVariant::Dynamic,
        identifier: TypeIdentifier::Name(type_name.to_string()),
        size: 1,
        alignment: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iceoryx2_bb_testing::assert_that;

    use crate::codec::Token;

    const TYPE_NAME: &str = "std_msgs/msg/String";
    const TYPE_HASH: &str =
        "RIHS01_df668c740482bbd48fb39d76a70dfd4bd59db1288021743503259e948f6b1a18";
    const TALKER_PUBLISHER_TOKEN: &str = "@ros2_lv/0/6eeb7dddf6026d46786c8f11706568af/0/11/MP/%/%/talker/%chatter/std_msgs::msg::dds_::String_/RIHS01_df668c740482bbd48fb39d76a70dfd4bd59db1288021743503259e948f6b1a18/::,7:,:,:,,";
    const ADD_TWO_INTS_SERVER_TOKEN: &str = "@ros2_lv/0/14cad03f5fb80bfe4d25373a53747a71/0/11/SS/%/%/add_two_ints_server/%add_two_ints/example_interfaces::srv::dds_::AddTwoInts_/RIHS01_e118de6bf5eeb66a2491b5bda11202e7b68f198d6f67922cf30364858239c81a/::,10:,:,:,,";
    const ADD_TWO_INTS_HASH: &str =
        "RIHS01_e118de6bf5eeb66a2491b5bda11202e7b68f198d6f67922cf30364858239c81a";

    fn translator(header: MirroredHeader, tokens: &[&str]) -> PassthroughTranslator {
        let mut graph = Graph::default();
        for token in tokens {
            graph.put(token, Token::parse(token).expect("the token parses"));
        }
        PassthroughTranslator {
            header,
            graph: Arc::new(Mutex::new(graph)),
        }
    }

    fn message_type() -> MessageType {
        MessageType {
            type_name: TYPE_NAME.to_string(),
            type_hash: TYPE_HASH.to_string(),
        }
    }

    #[test]
    fn a_topic_is_mirrored_as_its_cdr_bytes_with_the_configured_header() {
        let sut = translator(MirroredHeader::RosHeader, &[]);

        let local = sut.local(&message_type()).expect("the types translate");

        assert_that!(local.payload, eq cdr_payload_type(TYPE_NAME));
        assert_that!(local.user_header, eq MirroredHeader::RosHeader.type_description());
    }

    #[test]
    fn a_service_takes_the_type_hash_of_a_discovered_endpoint() {
        let sut = translator(MirroredHeader::None, &[TALKER_PUBLISHER_TOKEN]);
        let local = sut.local(&message_type()).expect("the types translate");

        assert_that!(sut.remote(&local), eq Ok(message_type()));
    }

    #[test]
    fn a_request_and_a_response_take_the_type_hash_of_a_discovered_server() {
        let sut = translator(MirroredHeader::None, &[ADD_TWO_INTS_SERVER_TOKEN]);
        for type_name in [
            "example_interfaces/srv/AddTwoInts_Request",
            "example_interfaces/srv/AddTwoInts_Response",
        ] {
            let message_type = MessageType {
                type_name: type_name.to_string(),
                type_hash: ADD_TWO_INTS_HASH.to_string(),
            };
            let local = sut.local(&message_type).expect("the types translate");

            assert_that!(sut.remote(&local), eq Ok(message_type));
        }
    }

    #[test]
    fn a_service_of_a_type_no_endpoint_has_is_refused() {
        let sut = translator(MirroredHeader::None, &[]);
        let local = sut.local(&message_type()).expect("the types translate");

        assert_that!(sut.remote(&local), eq Err(TranslationError::UnknownTypeHash));
    }

    #[test]
    fn a_plain_struct_payload_is_refused() {
        let sut = translator(MirroredHeader::None, &[TALKER_PUBLISHER_TOKEN]);
        let mut local = sut.local(&message_type()).expect("the types translate");
        local.payload.variant = TypeVariant::FixedSize;

        assert_that!(sut.remote(&local), eq Err(TranslationError::LayoutMismatch));
        assert_that!(sut.transcoders(&local, &message_type()).err(), eq Some(TranslationError::LayoutMismatch));
    }

    #[test]
    fn a_payload_not_named_after_a_ros_type_is_refused() {
        let sut = translator(MirroredHeader::None, &[TALKER_PUBLISHER_TOKEN]);
        let local = SampleTypes {
            payload: cdr_payload_type("String"),
            user_header: MirroredHeader::None.type_description(),
        };

        assert_that!(sut.remote(&local), eq Err(TranslationError::InvalidTypeName));
    }

    #[test]
    fn the_ros_header_passes_through_and_no_header_is_transcoded_away() {
        let with_header = translator(MirroredHeader::RosHeader, &[]);
        let without_header = translator(MirroredHeader::None, &[]);
        let local_with_header = with_header
            .local(&message_type())
            .expect("the types translate");
        let local_without_header = without_header
            .local(&message_type())
            .expect("the types translate");

        assert_that!(matches!(with_header.transcoders(&local_with_header, &message_type()), Ok(SampleTranscoders::TranscodeNone)), eq true);
        assert_that!(matches!(without_header.transcoders(&local_without_header, &message_type()), Ok(SampleTranscoders::TranscodeHeader(EmptyHeader))), eq true);
    }

    #[test]
    fn a_header_other_than_the_ros_header_is_refused() {
        let sut = translator(MirroredHeader::None, &[]);
        let mut local = sut.local(&message_type()).expect("the types translate");
        local.user_header = TypeDescription::from(&TypeDetail::new::<u64>(TypeVariant::FixedSize));

        assert_that!(sut.transcoders(&local, &message_type()).err(), eq Some(TranslationError::UnsupportedHeader));
    }
}
