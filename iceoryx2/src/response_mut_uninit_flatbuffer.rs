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
use crate::port::details::chunk::ChunkMut;
use crate::port::details::chunk_mut_shared_state::ChunkMutSharedState;
use crate::port::server::SharedServerState;
use crate::response_mut::ResponseMut;
use crate::response_mut_uninit::ResponseMutUninit;
use crate::service::marker::Flatbuffer;
use alloc::sync::Arc;
use core::fmt::Debug;
use core::marker::PhantomData;
use flatbuffers::{FlatBufferBuilder, WIPOffset};
use iceoryx2_bb_concurrency::atomic::AtomicUsize;
use iceoryx2_bb_elementary_traits::{iceoryx_send::IceoryxSend, zero_copy_send::ZeroCopySend};
use iceoryx2_bb_flatbuffers::ResizableMemory;
use iceoryx2_cal::shared_memory::ShmPointer;
use iceoryx2_cal::zero_copy_connection::ChannelId;

/// The memory used inside the [`FlatBufferBuilder`].
pub type FlatbufferMemory<Service> =
    ResizableMemory<ShmPointer, ChunkMutSharedState<Service, SharedServerState<Service>>>;

/// The FlatBuffers state of a [`ResponseMutUninit`].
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
    ResponsePayload: Debug + IceoryxSend + ?Sized,
    ResponseHeader: Debug + ZeroCopySend,
> ResponseMutUninit<Service, ResponsePayload, ResponseHeader>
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
                .cast::<crate::service::header::request_response::ResponseHeader>()
        };
        header.number_of_elements = memory_structure.payload_size;
        header.payload_offset = memory_structure.payload_offset;
    }
}

impl<Service: crate::service::Service, ResponsePayload, ResponseHeader: Debug + ZeroCopySend>
    ResponseMutUninit<Service, Flatbuffer<ResponsePayload>, ResponseHeader>
{
    pub(crate) fn new_flatbuffer(
        shared_state: &Service::ArcThreadSafetyPolicy<SharedServerState<Service>>,
        chunk: ChunkMut,
        shared_loan_counter: &Arc<AtomicUsize>,
        channel_id: ChannelId,
        connection_id: usize,
    ) -> Result<Self, LoanError> {
        let shared_state = ChunkMutSharedState::new(shared_state, &chunk);

        let mut new_self = Self {
            flatbuffer: FlatbufferState::new(),
            shared_state,
            chunk,
            channel_id,
            assume_init_was_called: false,
            shared_loan_counter: shared_loan_counter.clone(),
            connection_id,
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
        root: WIPOffset<ResponsePayload>,
    ) -> ResponseMut<Service, Flatbuffer<ResponsePayload>, ResponseHeader> {
        self.flatbuffer_builder().finish(root, None);
        let payload_ptr = self.flatbuffer_builder().finished_data().as_ptr();
        self.__internal_finish_serialized(payload_ptr);
        self.assume_init_was_called = true;

        ResponseMut {
            shared_loan_counter: self.shared_loan_counter.clone(),
            shared_state: self.shared_state.clone(),
            connection_id: self.connection_id,
            chunk: self.chunk.clone(),
            channel_id: self.channel_id,
            _response_header: PhantomData,
            _response_payload: PhantomData,
        }
    }
}
