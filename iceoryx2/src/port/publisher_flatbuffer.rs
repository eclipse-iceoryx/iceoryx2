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

use super::Publisher;
use crate::port::LoanError;
use crate::sample_mut_uninit::SampleMutUninit;
use crate::service;
use crate::service::marker::Flatbuffer;
use core::fmt::Debug;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;

impl<Service: service::Service, Payload: Debug, UserHeader: Default + Debug + ZeroCopySend>
    Publisher<Service, Flatbuffer<Payload>, UserHeader>
{
    /// Acquires a [`SampleMutUninit`] with an integrated flatbuffer builder.
    pub fn loan_flatbuffer(
        &self,
    ) -> Result<SampleMutUninit<Service, Flatbuffer<Payload>, UserHeader>, LoanError> {
        SampleMutUninit::<Service, Flatbuffer<Payload>, UserHeader>::new_flatbuffer(
            &self.publisher_shared_state,
            self.loan_chunk(1)?,
        )
    }
}
