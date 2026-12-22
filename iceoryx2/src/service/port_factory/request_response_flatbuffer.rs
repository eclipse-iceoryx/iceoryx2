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

use super::PortFactory;
use crate::service;
use core::fmt::Debug;
use iceoryx2_bb_elementary_traits::iceoryx_send::IceoryxSend;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_cal::static_storage::StaticStorage;

impl<
    Service: service::Service,
    RequestPayload: Debug + IceoryxSend + ?Sized,
    RequestHeader: Debug + ZeroCopySend,
    ResponsePayload: Debug + IceoryxSend + ?Sized,
    ResponseHeader: Debug + ZeroCopySend,
> PortFactory<Service, RequestPayload, RequestHeader, ResponsePayload, ResponseHeader>
{
    /// Returns the [`StaticStorageView`](iceoryx2_cal::static_storage::StaticStorageView) that contains the request's type definition. If the request type has no definition file stored, this function returns [`None`].
    pub fn request_type_definition(
        &self,
    ) -> Option<&<Service::StaticStorage as StaticStorage>::View> {
        self.service
            .additional_resource()
            .request_type_definition()
            .map(|v| v.view())
    }

    /// Returns the [`StaticStorageView`](iceoryx2_cal::static_storage::StaticStorageView) that contains the response's type definition. If the response type has no definition file stored, this function returns [`None`].
    pub fn response_type_definition(
        &self,
    ) -> Option<&<Service::StaticStorage as StaticStorage>::View> {
        self.service
            .additional_resource()
            .response_type_definition()
            .map(|v| v.view())
    }
}
