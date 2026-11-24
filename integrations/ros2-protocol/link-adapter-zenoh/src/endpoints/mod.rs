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

use std::time::{SystemTime, UNIX_EPOCH};

use iceoryx2_integrations_ros2_interop::RosHeader;
use iceoryx2_link_adapter::{SampleDestination, SampleLengths};

use crate::codec::MessageInfo;

pub mod publish_subscribe;
pub mod request_response;

pub use publish_subscribe::{PublishSubscribeEndpoints, PublishSubscribeEndpointsError};
pub use request_response::{RequestResponseEndpoints, RequestResponseEndpointsError};

pub(crate) fn source_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as i64
}

/// Writes the attachment as a [`RosHeader`] and `payload` into the
/// locations `destination` provides.
///
/// False when the destination does not honor the lengths.
pub(crate) fn write_message<'a>(
    destination: impl SampleDestination<'a>,
    message_info: &MessageInfo,
    payload: &[u8],
) -> bool {
    let lengths = SampleLengths {
        header: size_of::<RosHeader>(),
        payload: payload.len(),
    };
    let Some(locations) = destination.for_lengths(lengths) else {
        return false;
    };
    let header = RosHeader::from(message_info);
    let (gid, rest) = locations.header.split_at_mut(size_of_val(&header.gid));
    let (source_timestamp_ns, sequence_number) =
        rest.split_at_mut(size_of_val(&header.source_timestamp_ns));
    gid.copy_from_slice(&header.gid);
    source_timestamp_ns.copy_from_slice(&header.source_timestamp_ns.to_ne_bytes());
    sequence_number.copy_from_slice(&header.sequence_number.to_ne_bytes());
    locations.payload.copy_from_slice(payload);

    true
}
