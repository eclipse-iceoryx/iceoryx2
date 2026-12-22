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

use crate::config;
use crate::service::Service;
use crate::service::ServiceDetailsError;
use crate::service::marker;
use crate::service::resource::type_definition::TypeDefinitionStorage;
use crate::service::static_config::StaticConfig;
use crate::service::static_config::message_type_details::TypeDetail;
use alloc::vec::Vec;
use iceoryx2_bb_system_types::file_name::FileName;

#[doc(hidden)]
pub fn __internal_payload_type_definition<S: Service>(
    config: &config::Config,
    static_config: &StaticConfig,
) -> Result<Option<Vec<u8>>, ServiceDetailsError> {
    type_definition_of::<S>(
        config,
        static_config,
        &static_config
            .publish_subscribe()
            .message_type_details()
            .payload,
        &crate::service::resource::publish_subscribe::PAYLOAD_TYPE_DEFINITION,
    )
}

#[doc(hidden)]
pub fn __internal_request_type_definition<S: Service>(
    config: &config::Config,
    static_config: &StaticConfig,
) -> Result<Option<Vec<u8>>, ServiceDetailsError> {
    type_definition_of::<S>(
        config,
        static_config,
        &static_config
            .request_response()
            .request_message_type_details()
            .payload,
        &crate::service::resource::request_response::REQUEST_TYPE_DEFINITION,
    )
}

#[doc(hidden)]
pub fn __internal_response_type_definition<S: Service>(
    config: &config::Config,
    static_config: &StaticConfig,
) -> Result<Option<Vec<u8>>, ServiceDetailsError> {
    type_definition_of::<S>(
        config,
        static_config,
        &static_config
            .request_response()
            .response_message_type_details()
            .payload,
        &crate::service::resource::request_response::RESPONSE_TYPE_DEFINITION,
    )
}

fn type_definition_of<S: Service>(
    config: &config::Config,
    static_config: &StaticConfig,
    payload: &TypeDetail,
    name: &FileName,
) -> Result<Option<Vec<u8>>, ServiceDetailsError> {
    use iceoryx2_bb_container::string::String;

    if !marker::is_flatbuffer_type_name(payload.type_name().as_str()) {
        return Ok(None);
    }
    let bytes = TypeDefinitionStorage::<S>::read_schema(name, config, static_config)?;
    Ok(Some(bytes))
}
