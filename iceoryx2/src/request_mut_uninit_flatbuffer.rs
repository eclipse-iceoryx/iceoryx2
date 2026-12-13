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

use crate::port::LoanError;
use crate::port::client::ClientSharedState;
use crate::port::details::chunk::ChunkMut;
use crate::port::details::chunk_mut_shared_state::ChunkMutSharedState;
use crate::request_mut::RequestMut;
use crate::request_mut_uninit::RequestMutUninit;
use crate::service::marker::Flatbuffer;
use core::fmt::Debug;
use core::marker::PhantomData;
use flatbuffers::{FlatBufferBuilder, WIPOffset};
use iceoryx2_bb_elementary_traits::{iceoryx_send::IceoryxSend, zero_copy_send::ZeroCopySend};
use iceoryx2_bb_flatbuffers::ResizableMemory;
use iceoryx2_cal::shared_memory::ShmPointer;
use iceoryx2_cal::zero_copy_connection::ChannelId;

/// The memory used inside the [`FlatBufferBuilder`].
pub type FlatbufferMemory<Service> =
    ResizableMemory<ShmPointer, ChunkMutSharedState<Service, ClientSharedState<Service>>>;

/// The FlatBuffers state of a [`RequestMutUninit`].
pub(super) struct FlatbufferState<Service: crate::service::Service> {
    builder: Option<FlatBufferBuilder<'static, FlatbufferMemory<Service>>>,
}

impl<Service: crate::service::Service> FlatbufferState<Service> {
    pub(super) fn new() -> Self {
        Self { builder: None }
    }
}

impl<
    Service: crate::service::Service,
    RequestPayload: Debug + IceoryxSend + ?Sized,
    RequestHeader: Debug + ZeroCopySend,
    ResponsePayload: Debug + IceoryxSend + ?Sized,
    ResponseHeader: Debug + ZeroCopySend,
> RequestMutUninit<Service, RequestPayload, RequestHeader, ResponsePayload, ResponseHeader>
{
    #[doc(hidden)]
    pub fn __internal_create_resizable_memory(&self) -> FlatbufferMemory<Service> {
        self.shared_state.create_resizable_memory(&self.chunk)
    }

    #[doc(hidden)]
    pub fn __internal_finish_serialized(&mut self, payload_ptr: *const u8) {
        let memory_structure = self.shared_state.memory_structure(payload_ptr);
        self.chunk = memory_structure.chunk;

        let header = unsafe {
            &mut *self
                .chunk
                .header_mut_ptr()
                .cast::<crate::service::header::request_response::RequestHeader>()
        };
        header.number_of_elements = memory_structure.payload_size;
        header.payload_offset = memory_structure.payload_offset;
    }
}

impl<
    Service: crate::service::Service,
    RequestPayload,
    RequestHeader: Debug + ZeroCopySend,
    ResponsePayload: Debug + IceoryxSend + ?Sized,
    ResponseHeader: Debug + ZeroCopySend,
>
    RequestMutUninit<
        Service,
        Flatbuffer<RequestPayload>,
        RequestHeader,
        ResponsePayload,
        ResponseHeader,
    >
{
    pub(crate) fn new_flatbuffer(
        shared_state: &Service::ArcThreadSafetyPolicy<ClientSharedState<Service>>,
        chunk: ChunkMut,
        channel_id: ChannelId,
    ) -> Result<Self, LoanError> {
        let shared_state = ChunkMutSharedState::new(shared_state, &chunk);

        let mut new_self = Self {
            flatbuffer: FlatbufferState::new(),
            shared_state,
            chunk,
            channel_id,
            assume_init_was_called: false,
            _request_header: PhantomData,
            _request_payload: PhantomData,
            _response_header: PhantomData,
            _response_payload: PhantomData,
        };

        new_self.flatbuffer.builder = Some(FlatBufferBuilder::new_in(
            new_self.__internal_create_resizable_memory(),
        ));

        Ok(new_self)
    }

    /// Returns the internal [`FlatBufferBuilder`] that was constructed with the internal iceoryx2
    /// allocator to enable true zero-copy data transfer.
    pub fn flatbuffer_builder(
        &mut self,
    ) -> &mut FlatBufferBuilder<'static, FlatbufferMemory<Service>> {
        self.flatbuffer
            .builder
            .as_mut()
            .expect("Flatbuffer builder is set when using Flatbuffer marker.")
    }

    /// Finalize the Flatbuffer and initialize the sample. After that call the content can no longer be
    /// modified.
    pub fn assume_init(
        mut self,
        root: WIPOffset<RequestPayload>,
    ) -> RequestMut<
        Service,
        Flatbuffer<RequestPayload>,
        RequestHeader,
        ResponsePayload,
        ResponseHeader,
    > {
        self.flatbuffer_builder().finish(root, None);
        let payload_ptr = self.flatbuffer_builder().finished_data().as_ptr();
        self.__internal_finish_serialized(payload_ptr);
        self.assume_init_was_called = true;

        RequestMut {
            chunk: self.chunk.clone(),
            shared_state: self.shared_state.clone(),
            was_sample_sent: false,
            channel_id: self.channel_id,
            _request_payload: PhantomData,
            _request_header: PhantomData,
            _response_header: PhantomData,
            _response_payload: PhantomData,
        }
    }
}
