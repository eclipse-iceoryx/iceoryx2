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

use super::ChunkMut;
use iceoryx2_cal::shared_memory::ShmPointer;

impl ChunkMut {
    pub fn to_shm_pointer(&self) -> ShmPointer {
        ShmPointer {
            offset: self.offset,
            data_ptr: self.header,
        }
    }
}
