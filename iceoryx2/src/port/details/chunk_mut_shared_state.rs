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

use iceoryx2_bb_container::slotmap::SlotMapKey;
use iceoryx2_cal::{arc_sync_policy::ArcSyncPolicy, shm_allocator::PointerOffset};
use iceoryx2_log::fatal_panic;

use crate::port::details::chunk::ChunkMut;
use crate::port::details::data_segment_shared_state::DataSegmentSharedState;

#[cfg(feature = "flatbuffers")]
#[path = "chunk_mut_shared_state_flatbuffer.rs"]
mod chunk_mut_shared_state_flatbuffer;

#[cfg(feature = "flatbuffers")]
pub struct MemoryStructure {
    pub chunk: ChunkMut,
    pub payload_size: u64,
    pub payload_offset: u64,
}

#[derive(Debug)]
pub struct ChunkMutInnerSharedState {
    offset_to_chunk: PointerOffset,
    #[cfg(feature = "flatbuffers")]
    flatbuffer: chunk_mut_shared_state_flatbuffer::FlatbufferState,
    ref_count: usize,
}

#[derive(Debug)]
pub struct ChunkMutSharedState<Service: crate::service::Service, T: DataSegmentSharedState> {
    port_shared_state: Service::ArcThreadSafetyPolicy<T>,
    index: SlotMapKey,
}

impl<Service: crate::service::Service, T: DataSegmentSharedState> Clone
    for ChunkMutSharedState<Service, T>
{
    fn clone(&self) -> Self {
        let port_state = self.port_shared_state.lock();
        self.inner_state(&port_state).ref_count += 1;

        Self {
            port_shared_state: self.port_shared_state.clone(),
            index: self.index,
        }
    }
}

impl<Service: crate::service::Service, T: DataSegmentSharedState> Drop
    for ChunkMutSharedState<Service, T>
{
    fn drop(&mut self) {
        let port_state = self.port_shared_state.lock();
        let state = self.inner_state(&port_state);
        state.ref_count -= 1;

        if state.ref_count == 0 {
            port_state.return_loan(state.offset_to_chunk);
            port_state.loaned_chunks().remove(self.index);
        }
    }
}

impl<Service: crate::service::Service, T: DataSegmentSharedState> ChunkMutSharedState<Service, T> {
    pub fn new(port_shared_state: &Service::ArcThreadSafetyPolicy<T>, chunk: &ChunkMut) -> Self {
        let index = match port_shared_state.lock().loaned_chunks().insert(
            ChunkMutInnerSharedState {
                offset_to_chunk: chunk.offset(),
                #[cfg(feature = "flatbuffers")]
                flatbuffer: chunk_mut_shared_state_flatbuffer::FlatbufferState {
                    shm_raw_ptr: chunk.header_ptr() as usize,
                    slice_len: chunk.size(),
                },
                ref_count: 1,
            },
        ) {
            Some(index) => index,
            None => {
                fatal_panic!(from "ChunkMutSharedState::new()",
                    "This should never happen! The list of loaned chunks is full although the sender limits the number of loans to its capacity.");
            }
        };

        Self {
            port_shared_state: port_shared_state.clone(),
            index,
        }
    }

    fn inner_state<'a>(&self, port_state: &'a T) -> &'a mut ChunkMutInnerSharedState {
        match port_state.loaned_chunks().get_mut(self.index) {
            Some(state) => state,
            None => {
                fatal_panic!(from self,
                    "This should never happen! The loaned chunk is not contained in the list of loaned chunks.");
            }
        }
    }

    pub fn clone_shared_port_state(&self) -> Service::ArcThreadSafetyPolicy<T> {
        self.port_shared_state.clone()
    }

    pub fn call<SuccVal, ErrVal, F: FnOnce(&T) -> Result<SuccVal, ErrVal>>(
        &self,
        callback: F,
    ) -> Result<SuccVal, ErrVal> {
        callback(&self.port_shared_state.lock())
    }

    pub fn payload_size(&self) -> usize {
        self.port_shared_state.lock().payload_size()
    }
}
