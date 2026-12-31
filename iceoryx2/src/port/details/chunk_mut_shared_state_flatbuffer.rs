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

use super::{ChunkMutSharedState, MemoryStructure};
use crate::port::details::chunk::ChunkMut;
use crate::port::details::data_segment_shared_state::DataSegmentSharedState;
use core::alloc::Layout;
use iceoryx2_bb_elementary_traits::allocator::{AllocationGrowError, Grow};
use iceoryx2_bb_flatbuffers::{ResizableMemory, ResizableMemoryBuilder};
use iceoryx2_bb_memory::pool_allocator::ContentPlacement;
use iceoryx2_cal::arc_sync_policy::ArcSyncPolicy;
use iceoryx2_cal::shared_memory::ShmPointer;

/// Bundles the raw shared memory pointer and slice length that are only required for the
/// FlatBuffers builder integration.
#[derive(Debug)]
pub(super) struct FlatbufferState {
    pub(super) shm_raw_ptr: usize,
    pub(super) slice_len: usize,
}

impl<Service: crate::service::Service, T: DataSegmentSharedState> ChunkMutSharedState<Service, T> {
    pub fn create_resizable_memory(
        &self,
        chunk: &ChunkMut,
    ) -> ResizableMemory<ShmPointer, ChunkMutSharedState<Service, T>> {
        let port_state = self.port_shared_state.lock();
        let allocation_strategy = port_state.allocation_strategy();
        let reserved_header_len = port_state.header_len();
        let available_payload_memory = chunk.size() - port_state.header_len();

        self.inner_state(&port_state).flatbuffer.slice_len = available_payload_memory;

        ResizableMemoryBuilder::new(chunk.to_shm_pointer())
            .allocation_strategy(allocation_strategy)
            .initial_layout(unsafe {
                Layout::from_size_align_unchecked(
                    chunk.size(),
                    port_state.message_type_details().header.alignment,
                )
            })
            .reserved_header_len(reserved_header_len)
            .create(self.clone())
    }

    pub fn memory_structure(&self, payload_ptr: *const u8) -> MemoryStructure {
        let port_state = self.port_shared_state.lock();
        let state = self.inner_state(&port_state);

        let message_type_details = port_state.message_type_details();
        let header = state.flatbuffer.shm_raw_ptr as *mut u8;
        let user_header = message_type_details
            .user_header_ptr_from_header(header)
            .cast_mut();
        let payload = message_type_details
            .payload_ptr_from_header(header)
            .cast_mut();
        let header_len = message_type_details.all_headers_len();

        let payload_size = state.flatbuffer.slice_len;
        let chunk = ChunkMut {
            offset: state.offset_to_chunk,
            size: payload_size + header_len,
            header,
            user_header,
            payload,
        };

        let payload_offset = payload_ptr as usize - chunk.payload_ptr() as usize;

        MemoryStructure {
            chunk,
            payload_size: payload_size as u64,
            payload_offset: payload_offset as u64,
        }
    }
}

impl<Service: crate::service::Service, T: DataSegmentSharedState> Grow<ShmPointer>
    for ChunkMutSharedState<Service, T>
{
    unsafe fn grow(
        &self,
        ptr: ShmPointer,
        old_layout: Layout,
        new_layout: Layout,
        content_placement: ContentPlacement,
    ) -> Result<ShmPointer, AllocationGrowError> {
        let port_state = self.port_shared_state.lock();
        let ptr = unsafe { port_state.grow(ptr, old_layout, new_layout, content_placement) }?;
        let state = self.inner_state(&port_state);

        state.offset_to_chunk = ptr.offset;
        state.flatbuffer.shm_raw_ptr = ptr.data_ptr as usize;

        // The layout covers the headers, the slice length only the payload.
        state.flatbuffer.slice_len = new_layout.size() - port_state.header_len();

        Ok(ptr)
    }
}
