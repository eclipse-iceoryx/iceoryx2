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

use std::sync::Arc;

use pyo3::prelude::*;

use crate::error::{UserTriggerNotifyError, UserTriggerResetError};

pub(crate) enum UserTriggerType {
    Ipc(Arc<iceoryx2::user_trigger::UserTrigger<crate::IpcService>>),
    Local(Arc<iceoryx2::user_trigger::UserTrigger<crate::LocalService>>),
}

#[pyclass]
/// Wakes up a `WaitSet` from any thread of the process.
/// Can be created via `Node.create_user_trigger`.
pub struct UserTrigger(pub(crate) UserTriggerType);

#[pymethods]
impl UserTrigger {
    /// Wakes up every `WaitSet` the `UserTrigger` is attached to, until it is reset with
    /// `UserTrigger.reset`.
    /// On error it emits `UserTriggerNotifyError`.
    pub fn notify(&self) -> PyResult<()> {
        match &self.0 {
            UserTriggerType::Ipc(v) => v
                .notify()
                .map_err(|e| UserTriggerNotifyError::new_err(format!("{e:?}"))),
            UserTriggerType::Local(v) => v
                .notify()
                .map_err(|e| UserTriggerNotifyError::new_err(format!("{e:?}"))),
        }
    }

    /// Consumes all notifications. Returns `True` when the `UserTrigger` was notified since
    /// the last reset, otherwise `False`.
    /// On error it emits `UserTriggerResetError`.
    pub fn reset(&self) -> PyResult<bool> {
        match &self.0 {
            UserTriggerType::Ipc(v) => v
                .reset()
                .map_err(|e| UserTriggerResetError::new_err(format!("{e:?}"))),
            UserTriggerType::Local(v) => v
                .reset()
                .map_err(|e| UserTriggerResetError::new_err(format!("{e:?}"))),
        }
    }
}
