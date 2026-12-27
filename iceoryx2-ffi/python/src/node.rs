// Copyright (c) 2025 Contributors to the Eclipse Foundation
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

use crate::{
    cleanup_state::CleanupState,
    config::Config,
    duration::Duration,
    error::{NodeListFailure, NodeWaitFailure, ServiceRemoveError, UserTriggerCreateError},
    messaging_pattern::MessagingPattern,
    node_name::NodeName,
    node_state::{AliveNodeView, AliveNodeViewType, DeadNodeView, DeadNodeViewType, NodeState},
    parc::Parc,
    service_builder::{ServiceBuilder, ServiceBuilderType},
    service_name::ServiceName,
    service_type::ServiceType,
    signal_handling_mode::SignalHandlingMode,
    unique_node_id::UniqueNodeId,
    user_trigger::{UserTrigger, UserTriggerType},
    waitset_builder::{WaitSetBuilder, WaitSetBuilderType},
};

pub(crate) enum NodeType {
    Ipc(iceoryx2::node::Node<crate::IpcService>),
    Local(iceoryx2::node::Node<crate::LocalService>),
}

#[pyclass]
/// The central entry point of iceoryx2. Represents a node of the iceoryx2
/// system. One process can have arbitrary many nodes but usually it should be
/// only one node per process.
/// Can be created via the `NodeBuilder`.
pub struct Node(pub(crate) Parc<NodeType>);

#[pymethods]
impl Node {
    pub fn __str__(&self) -> String {
        match &*self.0.lock() {
            NodeType::Ipc(node) => format!("{node:?}"),
            NodeType::Local(node) => format!("{node:?}"),
        }
    }

    #[getter]
    /// Returns the name of the node inside a `NodeName`.
    pub fn name(&self) -> NodeName {
        match &*self.0.lock() {
            NodeType::Ipc(node) => NodeName(node.name().clone()),
            NodeType::Local(node) => NodeName(node.name().clone()),
        }
    }

    #[getter]
    /// Returns the `config.Config` that the `Node` will use to create any iceoryx2 entity.
    pub fn config(&self) -> Config {
        match &*self.0.lock() {
            NodeType::Ipc(node) => Config(Parc::new(node.config().clone())),
            NodeType::Local(node) => Config(Parc::new(node.config().clone())),
        }
    }

    #[getter]
    /// Returns the unique id of the `Node`.
    pub fn id(&self) -> UniqueNodeId {
        match &*self.0.lock() {
            NodeType::Ipc(node) => UniqueNodeId(*node.id()),
            NodeType::Local(node) => UniqueNodeId(*node.id()),
        }
    }

    #[staticmethod]
    /// Returns the `NodeState` of every `Node` under a provided config.
    /// On failure it emits a `NodeListFailure`.
    pub fn list(service_type: &ServiceType, config: &Config) -> PyResult<Vec<NodeState>> {
        let mut states = vec![];

        match service_type {
            ServiceType::Ipc => {
                iceoryx2::prelude::Node::<crate::IpcService>::list(&config.0.lock(), |state| {
                    match state {
                        iceoryx2::node::NodeState::Alive(a) => {
                            states.push(NodeState::Alive(AliveNodeView(AliveNodeViewType::Ipc(a))))
                        }
                        iceoryx2::node::NodeState::Dead(a) => {
                            states.push(NodeState::Dead(DeadNodeView(DeadNodeViewType::Ipc(a))))
                        }
                        iceoryx2::node::NodeState::Inaccessible(a) => {
                            states.push(NodeState::Inaccessible(UniqueNodeId(a)))
                        }
                        iceoryx2::node::NodeState::Undefined(a) => {
                            states.push(NodeState::Undefined(UniqueNodeId(a)))
                        }
                    }

                    iceoryx2::prelude::CallbackProgression::Continue
                })
                .map_err(|e| NodeListFailure::new_err(format!("{e:?}")))?
            }
            ServiceType::Local => {
                iceoryx2::prelude::Node::<crate::LocalService>::list(&config.0.lock(), |state| {
                    match state {
                        iceoryx2::node::NodeState::Alive(a) => states
                            .push(NodeState::Alive(AliveNodeView(AliveNodeViewType::Local(a)))),
                        iceoryx2::node::NodeState::Dead(a) => {
                            states.push(NodeState::Dead(DeadNodeView(DeadNodeViewType::Local(a))))
                        }
                        iceoryx2::node::NodeState::Inaccessible(a) => {
                            states.push(NodeState::Inaccessible(UniqueNodeId(a)))
                        }
                        iceoryx2::node::NodeState::Undefined(a) => {
                            states.push(NodeState::Undefined(UniqueNodeId(a)))
                        }
                    }

                    iceoryx2::prelude::CallbackProgression::Continue
                })
                .map_err(|e| NodeListFailure::new_err(format!("{e:?}")))?
            }
        };

        Ok(states)
    }

    /// Instantiates a `ServiceBuilder` for a service with the provided name.
    pub fn service_builder(&self, name: &ServiceName) -> ServiceBuilder {
        match &*self.0.lock() {
            NodeType::Ipc(node) => ServiceBuilder(Parc::new(ServiceBuilderType::Ipc(
                node.service_builder(&name.0),
            ))),
            NodeType::Local(node) => ServiceBuilder(Parc::new(ServiceBuilderType::Local(
                node.service_builder(&name.0),
            ))),
        }
    }

    /// Instantiates a `WaitSetBuilder`
    pub fn waitset_builder(&self) -> WaitSetBuilder {
        match &*self.0.lock() {
            NodeType::Ipc(node) => {
                WaitSetBuilder(Parc::new(WaitSetBuilderType::Ipc(node.waitset_builder())))
            }
            NodeType::Local(node) => {
                WaitSetBuilder(Parc::new(WaitSetBuilderType::Local(node.waitset_builder())))
            }
        }
    }

    /// Creates a `UserTrigger` or emits a `UserTriggerCreateError` on failure.
    pub fn create_user_trigger(&self) -> PyResult<UserTrigger> {
        match &*self.0.lock() {
            NodeType::Ipc(node) => Ok(UserTrigger(UserTriggerType::Ipc(Arc::new(
                node.create_user_trigger()
                    .map_err(|e| UserTriggerCreateError::new_err(format!("{e:?}")))?,
            )))),
            NodeType::Local(node) => Ok(UserTrigger(UserTriggerType::Local(Arc::new(
                node.create_user_trigger()
                    .map_err(|e| UserTriggerCreateError::new_err(format!("{e:?}")))?,
            )))),
        }
    }

    /// Waits for a given ``cycle_time``.
    /// On failure it emits a `NodeWaitFailure`.
    pub fn wait(&self, cycle_time: &Duration, py: Python<'_>) -> PyResult<()> {
        py.detach(move || {
            match &*self.0.lock() {
                NodeType::Ipc(node) => node
                    .wait(cycle_time.0)
                    .map_err(|e| NodeWaitFailure::new_err(format!("{e:?}")))?,
                NodeType::Local(node) => node
                    .wait(cycle_time.0)
                    .map_err(|e| NodeWaitFailure::new_err(format!("{e:?}")))?,
            };

            Ok(())
        })
    }

    #[getter]
    /// Returns the `SignalHandlingMode` with which the `Node` was created.
    pub fn signal_handling_mode(&self) -> SignalHandlingMode {
        match &*self.0.lock() {
            NodeType::Ipc(node) => node.signal_handling_mode().into(),
            NodeType::Local(node) => node.signal_handling_mode().into(),
        }
    }

    /// Removes a `Service` by force. This shall be used if the
    /// resources could not be removed in a previous run and now it is no longer possible to
    /// open the service.
    ///
    /// # Safety
    ///
    /// No other process shall continue to use the service.
    ///
    pub fn force_remove_service(
        &self,
        name: &ServiceName,
        messaging_pattern: &MessagingPattern,
    ) -> PyResult<bool> {
        match &*self.0.lock() {
            NodeType::Ipc(node) => unsafe {
                Ok(node
                    .force_remove_service(&name.0, (*messaging_pattern).clone().into())
                    .map_err(|e| ServiceRemoveError::new_err(format!("{e:?}")))?)
            },
            NodeType::Local(node) => unsafe {
                Ok(node
                    .force_remove_service(&name.0, (*messaging_pattern).clone().into())
                    .map_err(|e| ServiceRemoveError::new_err(format!("{e:?}")))?)
            },
        }
    }

    /// Removes the stale system resources of every dead `Node`. A dead `Node` is also
    /// removed from every registered `Service`.
    ///
    /// If a `Node` cannot be cleaned up since the process has insufficient permissions then
    /// the `Node` is skipped.
    pub fn try_cleanup_dead_nodes(&self) -> CleanupState {
        match &*self.0.lock() {
            NodeType::Ipc(node) => CleanupState(node.try_cleanup_dead_nodes()),
            NodeType::Local(node) => CleanupState(node.try_cleanup_dead_nodes()),
        }
    }

    /// Removes the stale system resources of every dead `Node`. A dead `Node` is also
    /// removed from every registered `Service`.
    ///
    /// If a `Node` cannot be cleaned up since the process has insufficient permissions then the
    /// `Node` is skipped. If it is currently being cleaned up by another process then the
    /// cleaner will wait until the timeout as either passed or the cleaned was finished.
    ///
    /// The timeout is applied to every individual dead `Node` the function needs to wait on.
    pub fn blocking_cleanup_dead_nodes(&self, timeout: &Duration) -> CleanupState {
        match &*self.0.lock() {
            NodeType::Ipc(node) => CleanupState(node.blocking_cleanup_dead_nodes(timeout.0)),
            NodeType::Local(node) => CleanupState(node.blocking_cleanup_dead_nodes(timeout.0)),
        }
    }
}
