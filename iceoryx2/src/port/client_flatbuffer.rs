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

use super::Client;
use crate::port::LoanError;
use crate::request_mut_uninit::RequestMutUninit;
use crate::service;
use crate::service::marker::Flatbuffer;
use core::fmt::Debug;
use iceoryx2_bb_elementary_traits::iceoryx_send::IceoryxSend;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;

impl<
    Service: service::Service,
    RequestPayload,
    RequestHeader: Default + Debug + ZeroCopySend,
    ResponsePayload: Debug + IceoryxSend + ?Sized,
    ResponseHeader: Debug + ZeroCopySend,
> Client<Service, Flatbuffer<RequestPayload>, RequestHeader, ResponsePayload, ResponseHeader>
{
    /// Acquires a [`RequestMutUninit`] with an integrated flatbuffer builder.
    pub fn loan_flatbuffer(
        &self,
    ) -> Result<
        RequestMutUninit<
            Service,
            Flatbuffer<RequestPayload>,
            RequestHeader,
            ResponsePayload,
            ResponseHeader,
        >,
        LoanError,
    > {
        let (chunk, channel_id) = self.loan_chunk(1)?;

        RequestMutUninit::new_flatbuffer(&self.client_shared_state, chunk, channel_id)
    }
}
