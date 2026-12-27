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

use alloc::boxed::Box;

use iceoryx2::identifiers::UniqueNodeId;
use iceoryx2::node::{Node, NodeState, NodeView};
use iceoryx2::port::listener::Listener;
use iceoryx2::prelude::CallbackProgression;
use iceoryx2::service::service_name::ServiceName;
use iceoryx2::service::{Service, ServiceDetails};
use iceoryx2_bb_elementary::generation::Generation;
use iceoryx2_link_backend::resolver::{Resolution, Resolver};
use iceoryx2_link_backend::service_description::ServiceDescription;
use iceoryx2_link_backend::{Backend, Reactive, Refusal, RemoteDescription, RemoteId, WakeService};
use iceoryx2_log::{fail, origin};

use crate::bridge::{Bridges, PropagateError};
use crate::discovery::AnnouncementState;
use crate::discovery::DiscoveryState;
use crate::wake::{Wake, WakeCreationError};

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum DiscoveryError {
    LocalDiscovery,
    BackendListing,
    Announcement,
}

impl core::fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "DiscoveryError::{self:?}")
    }
}

impl core::error::Error for DiscoveryError {}

/// Extends the local `iceoryx2` system across a boundary through one
/// backend.
pub struct Link<S: Service, B: Backend<S>> {
    backend: B,
    state: DiscoveryState<RemoteId<S, B>, RemoteDescription<S, B>, Refusal<S, B>>,
    announcements: AnnouncementState,
    bridges: Bridges<S, B>,
    /// Whether the link bridges a service, by its name.
    filter: Box<dyn Fn(&ServiceName) -> bool>,
    /// Whether propagation reports counts of propagated data.
    monitoring: bool,
    /// Whether propagation notifies the event services of delivered samples.
    notifications: bool,
    /// A reactive link's wake service.
    wake: Option<Wake>,
    // Placed last on purpose, required for clean-up order.
    node: Node<S>,
}

impl<S: Service, B: Backend<S>> Link<S, B> {
    /// Creates a link between the services visible to `node` and the provided
    /// `backend`.
    pub fn new(node: Node<S>, backend: B) -> Self {
        Self {
            backend,
            state: DiscoveryState::default(),
            announcements: AnnouncementState::default(),
            bridges: Bridges::default(),
            filter: Box::new(|_| true),
            monitoring: false,
            notifications: false,
            wake: None,
            node,
        }
    }

    /// Restricts the link to the services whose name `filter` admits, both
    /// the local services it exports and the mirrors it creates.
    pub fn with_filter(mut self, filter: impl Fn(&ServiceName) -> bool + 'static) -> Self {
        self.filter = Box::new(filter);
        self
    }

    /// Reports what every bridge moved each propagation at trace log level.
    pub fn with_monitoring(mut self) -> Self {
        self.monitoring = true;
        self
    }

    /// Notifies the event service named after a service whenever samples
    /// were delivered to it.
    pub fn with_notifications(mut self) -> Self {
        self.notifications = true;
        self
    }

    /// The node the link participates in the local system as.
    pub fn node(&self) -> &Node<S> {
        &self.node
    }

    /// Runs one discovery cycle. Updates the discovery state from the local
    /// and the opposing side's listings, resolves what changed, opens and
    /// closes bridges to match, and announces what is exported. If the local
    /// listing is incomplete, previously discovered services and bridges are
    /// retained and no announcements are withdrawn. Services listed before
    /// the error may still be added or refreshed on the next cycle.
    pub fn discover(&mut self) -> Result<(), DiscoveryError> {
        let origin = origin!("Link::discover");
        let Self {
            node,
            backend,
            state,
            announcements,
            bridges,
            filter,
            ..
        } = self;

        // Update the state from the local services other nodes hold a port on.
        if let Some(mut update) = state.update_locals(Generation::Untracked) {
            let mut details_error = None;
            let listed = S::list(node.config(), |result| {
                let details = match result {
                    Ok(details) => details,
                    Err(error) => {
                        details_error = Some(error);
                        return CallbackProgression::Stop;
                    }
                };
                if is_offered_by_others(&details, node.id()) {
                    let config = &details.static_details;
                    let creation_id = config.unique_service_id().value();
                    if !update.seen(config.service_hash(), creation_id)
                        && let Ok(description) =
                            ServiceDescription::load::<S>(node.config(), config)
                    {
                        update.insert(creation_id, description);
                    }
                }
                CallbackProgression::Continue
            });
            fail!(
                from origin,
                when listed,
                with DiscoveryError::LocalDiscovery,
                "Failed to list the local services"
            );
            if let Some(error) = details_error {
                fail!(from origin, with DiscoveryError::LocalDiscovery,
                    "Failed to acquire local service details: {error}");
            }
            update.finalize();
        }

        // The resolver borrows the backend until the remote services are resolved.
        {
            // Update the state from the opposing side's listing, each remote under its service.
            let resolver = backend.resolver();
            let generation = backend.generation();
            if let Some(mut update) = state.update_remotes(generation) {
                let mut on_remote = |id: &RemoteId<S, B>, remote: &RemoteDescription<S, B>| {
                    if update.seen(id, remote) {
                        return;
                    }
                    match resolver.service_hash(remote) {
                        Ok(Some(hash)) => update.insert(hash, id.clone(), remote.clone()),
                        Ok(None) => {}
                        Err(refusal) => update.refuse(id.clone(), refusal),
                    }
                };
                fail!(
                    from origin,
                    when backend.list(&mut on_remote),
                    with DiscoveryError::BackendListing,
                    "Failed to list the opposing side"
                );
                update.finalize();
            }

            // Resolve each service a side of which changed.
            for unresolved in state.unresolved() {
                unresolved.resolve(|local, remotes| {
                    let resolution = resolver.resolve(local, remotes);

                    // Leave the service out when the filter rejects the name it bridges.
                    let bridged = match &resolution {
                        Resolution::Exported(_) => local.map(ServiceDescription::name),
                        Resolution::Imported(mirror, _) => Some(mirror.name()),
                        Resolution::Refused(_) | Resolution::OutOfScope => None,
                    };
                    match bridged {
                        Some(name) if !filter(&name) => Resolution::OutOfScope,
                        _ => resolution,
                    }
                });
            }
        }

        // Open and close bridges to match what resolved.
        bridges.reconcile(node, backend, state.bridgeable());

        // Announce the exported services to the opposing side.
        let mut update = announcements.update(|announcement| backend.announce(announcement));
        let exported = state
            .exported()
            .filter(|exported| bridges.contains(&exported.description.hash()));
        for exported in exported {
            fail!(
                from origin,
                when update.announce(exported.description, exported.creation_id),
                with DiscoveryError::Announcement,
                "Failed to announce {}", exported.description.name()
            );
        }
        fail!(
            from origin,
            when update.finalize(),
            with DiscoveryError::Announcement,
            "Failed to withdraw a service no longer exported"
        );

        Ok(())
    }

    /// Moves the samples and notifications pending on every bridge in both
    /// directions.
    pub fn propagate(&mut self) -> Result<(), PropagateError> {
        self.bridges
            .propagate(&self.node, self.monitoring, self.notifications)
    }

    /// The bridges the link currently holds.
    pub fn bridges(&self) -> &Bridges<S, B> {
        &self.bridges
    }
}

impl<S: Service, B: Backend<S> + Reactive> Link<S, B> {
    /// Get the listener on the link's wake service which is signalled whenever
    /// there is work to do.
    pub fn listener(&mut self) -> Result<Listener<WakeService>, WakeCreationError> {
        let origin = origin!("Link::listener");
        match &self.wake {
            Some(wake) => wake.listener(),
            None => {
                let (wake, listener) = fail!(
                    from origin,
                    when self.create_wake(),
                    "Failed to create the wake"
                );
                self.wake = Some(wake);
                Ok(listener)
            }
        }
    }

    /// Creates the wake service and its first listener, then attaches the
    /// backend.
    fn create_wake(&mut self) -> Result<(Wake, Listener<WakeService>), WakeCreationError> {
        let origin = origin!("Link::create_wake");
        let wake = fail!(
            from origin,
            when Wake::create(self.node.config(), self.node.id()),
            "Failed to create the wake service"
        );
        let listener = fail!(
            from origin,
            when wake.listener(),
            "Failed to create the wake listener"
        );
        let handle = fail!(
            from origin,
            when wake.handle(),
            "Failed to create the wake handle"
        );
        self.backend.attach(handle);
        Ok((wake, listener))
    }
}

/// Whether a node other than `own_node` holds a port on the service.
fn is_offered_by_others<S: Service>(details: &ServiceDetails<S>, own_node: &UniqueNodeId) -> bool {
    details.dynamic_details.as_ref().is_some_and(|dynamic| {
        dynamic.nodes.iter().any(|node| match node {
            NodeState::Alive(view) => view.id() != own_node,
            NodeState::Inaccessible(id) | NodeState::Undefined(id) => id != own_node,
            NodeState::Dead(_) => false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use iceoryx2::config::Config;
    use iceoryx2::node::NodeBuilder;
    use iceoryx2::service::local;
    use iceoryx2::service::service_name::ServiceName;
    use iceoryx2::testing::{generate_isolated_config, generate_service_name};
    use iceoryx2_bb_testing::assert_that;

    /// The names of the services a node other than `own_node`
    /// holds a port on.
    fn offered(config: &Config, own_node: &UniqueNodeId) -> alloc::vec::Vec<ServiceName> {
        let mut offered = alloc::vec::Vec::new();
        local::Service::list(config, |result| {
            let details = result.expect("service details are available");
            if is_offered_by_others(&details, own_node) {
                offered.push(*details.static_details.name());
            }
            CallbackProgression::Continue
        })
        .expect("listing succeeds");
        offered
    }

    #[test]
    fn services_held_by_other_nodes_are_offered() {
        let config = generate_isolated_config();
        let link_node = NodeBuilder::new()
            .config(&config)
            .create::<local::Service>()
            .expect("node is created");
        let app_node = NodeBuilder::new()
            .config(&config)
            .create::<local::Service>()
            .expect("node is created");
        let service_name = generate_service_name();
        let _service = app_node
            .service_builder(&service_name)
            .publish_subscribe::<u64>()
            .create()
            .expect("service is created");

        assert_that!(offered(&config, link_node.id()), eq alloc::vec![service_name]);
    }

    #[test]
    fn services_held_only_by_the_link_are_not_offered() {
        let config = generate_isolated_config();
        let link_node = NodeBuilder::new()
            .config(&config)
            .create::<local::Service>()
            .expect("node is created");
        let _service = link_node
            .service_builder(&generate_service_name())
            .publish_subscribe::<u64>()
            .create()
            .expect("service is created");

        assert_that!(offered(&config, link_node.id()), len 0);
    }

    #[test]
    fn services_others_let_go_of_stop_being_offered() {
        let config = generate_isolated_config();
        let link_node = NodeBuilder::new()
            .config(&config)
            .create::<local::Service>()
            .expect("node is created");
        let app_node = NodeBuilder::new()
            .config(&config)
            .create::<local::Service>()
            .expect("node is created");
        let service_name = generate_service_name();
        let _link_service = link_node
            .service_builder(&service_name)
            .publish_subscribe::<u64>()
            .create()
            .expect("service is created");
        let app_service = app_node
            .service_builder(&service_name)
            .publish_subscribe::<u64>()
            .open()
            .expect("service is opened");

        assert_that!(offered(&config, link_node.id()), len 1);

        drop(app_service);

        assert_that!(offered(&config, link_node.id()), len 0);
    }
}

#[cfg(all(test, unix))]
mod failed_listing_tests {
    extern crate std;

    use super::*;
    use alloc::{format, string::String, vec, vec::Vec};
    use core::convert::Infallible;
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
        rc::Rc,
    };

    use iceoryx2::config::Config;
    use iceoryx2::node::NodeBuilder;
    use iceoryx2::port::event_id::EventId;
    use iceoryx2::service::ipc;
    use iceoryx2::service::port_factory::PortFactory;
    use iceoryx2::service::service_hash::ServiceHash;
    use iceoryx2::testing::{generate_isolated_config, generate_service_name};
    use iceoryx2_bb_concurrency::cell::RefCell;
    use iceoryx2_link_backend::relay::{
        EventRelay, RelayBuilder, RelayFactory, UnsupportedRelay, UnsupportedRelayBuilder,
    };
    use iceoryx2_link_backend::resolver::Resolver;
    use iceoryx2_link_backend::service_description::{
        EventDescription, PublishSubscribeDescription, RequestResponseDescription,
    };
    use iceoryx2_link_backend::{Announcement, OnRemote};

    fn static_config_path(config: &Config, hash: &ServiceHash) -> PathBuf {
        use iceoryx2::config::internal::{dirs, suffix};

        PathBuf::from(dirs::service_static_config_dir_hint(config).as_str()).join(format!(
            "{}{}{}",
            config.global.prefix,
            hash,
            suffix::SERVICE_STATIC_CONFIG_STORAGE
        ))
    }

    fn write_static_config(path: &Path, contents: &[u8]) {
        let original_permissions = fs::metadata(path)
            .expect("stat static config")
            .permissions();
        let mut writable_permissions = original_permissions.clone();
        writable_permissions.set_mode(original_permissions.mode() | 0o200);
        fs::set_permissions(path, writable_permissions).expect("make static config writable");
        let write_result = fs::write(path, contents);
        let restore_result = fs::set_permissions(path, original_permissions);
        restore_result.expect("restore static config permissions");
        write_result.expect("write static config");
    }

    struct CorruptedStaticConfig {
        path: PathBuf,
        original: Vec<u8>,
    }

    impl CorruptedStaticConfig {
        fn new(config: &Config, hash: &ServiceHash) -> Self {
            let path = static_config_path(config, hash);
            let original = fs::read(&path).expect("read static config");
            write_static_config(&path, b"invalid static service config");
            Self { path, original }
        }
    }

    impl Drop for CorruptedStaticConfig {
        fn drop(&mut self) {
            write_static_config(&self.path, &self.original);
        }
    }

    #[derive(Clone)]
    struct BackendStub {
        announcements: Rc<RefCell<Vec<(bool, ServiceHash)>>>,
    }

    struct EventStub;

    impl EventRelay<ipc::Service> for EventStub {
        type SendError = Infallible;
        type ReceiveError = Infallible;

        fn send(&mut self, _: EventId) -> Result<(), Self::SendError> {
            Ok(())
        }

        fn receive(&mut self) -> Result<Option<EventId>, Self::ReceiveError> {
            Ok(None)
        }
    }

    struct EventBuilderStub;

    impl RelayBuilder for EventBuilderStub {
        type CreationError = Infallible;
        type Relay = EventStub;

        fn create(self) -> Result<Self::Relay, Self::CreationError> {
            Ok(EventStub)
        }
    }

    impl RelayFactory<ipc::Service> for BackendStub {
        type RemoteDescription = ();
        type PublishSubscribeRelay = UnsupportedRelay<ipc::Service>;
        type PublishSubscribeBuilder<'a> = UnsupportedRelayBuilder<ipc::Service>;
        type RequestResponseRelay = UnsupportedRelay<ipc::Service, u8>;
        type EventRelay = EventStub;
        type RequestResponseBuilder<'a> = UnsupportedRelayBuilder<ipc::Service, u8>;
        type EventBuilder<'a> = EventBuilderStub;

        fn publish_subscribe<'a>(
            &'a mut self,
            _: PublishSubscribeDescription<'a>,
            _: &'a (),
        ) -> Self::PublishSubscribeBuilder<'a>
        where
            Self: 'a,
        {
            UnsupportedRelayBuilder::new()
        }

        fn request_response<'a>(
            &'a mut self,
            _: RequestResponseDescription<'a>,
            _: &'a (),
        ) -> Self::RequestResponseBuilder<'a>
        where
            Self: 'a,
        {
            UnsupportedRelayBuilder::new()
        }

        fn event<'a>(&'a mut self, _: EventDescription<'a>, _: &'a ()) -> Self::EventBuilder<'a>
        where
            Self: 'a,
        {
            EventBuilderStub
        }
    }

    impl Resolver<ipc::Service> for BackendStub {
        type RemoteId = u8;
        type RemoteDescription = ();
        type Refusal = String;

        fn service_hash(&self, _: &()) -> Result<Option<ServiceHash>, Self::Refusal> {
            Ok(None)
        }

        fn resolve<'a>(
            &self,
            local: Option<&ServiceDescription>,
            _: impl Iterator<Item = &'a ()> + Clone,
        ) -> Resolution<(), String> {
            if local.is_some() {
                Resolution::Exported(())
            } else {
                Resolution::OutOfScope
            }
        }
    }

    impl Backend<ipc::Service> for BackendStub {
        type ListError = Infallible;
        type AnnouncementError = Infallible;
        type RemoteId = u8;
        type RemoteDescription = ();
        type Refusal = String;
        type Resolver<'a> = Self;
        type PublishSubscribeRelay = UnsupportedRelay<ipc::Service>;
        type RequestResponseRelay = UnsupportedRelay<ipc::Service, u8>;
        type EventRelay = EventStub;
        type RelayFactory<'a> = Self;

        fn list(&self, _: &mut OnRemote<'_, ipc::Service, Self>) -> Result<(), Self::ListError> {
            Ok(())
        }

        fn resolver(&self) -> Self::Resolver<'_> {
            self.clone()
        }

        fn relay_factory(&mut self) -> Self::RelayFactory<'_> {
            self.clone()
        }

        fn announce(
            &mut self,
            announcement: Announcement<'_>,
        ) -> Result<(), Self::AnnouncementError> {
            self.announcements.borrow_mut().push(match announcement {
                Announcement::Offered(description) => (true, description.hash()),
                Announcement::Withdrawn(hash) => (false, hash),
            });
            Ok(())
        }
    }

    #[test]
    fn incomplete_local_scan_keeps_bridges_and_never_falsely_withdraws() {
        let config = generate_isolated_config();
        let app_node = NodeBuilder::new()
            .config(&config)
            .create::<ipc::Service>()
            .expect("create app node");
        let absent = app_node
            .service_builder(&generate_service_name())
            .event()
            .create()
            .expect("create service");
        let damaged = app_node
            .service_builder(&generate_service_name())
            .event()
            .create()
            .expect("create service");
        let absent_hash = *absent.service_hash();
        let damaged_hash = *damaged.service_hash();
        let link_node = NodeBuilder::new()
            .config(&config)
            .create::<ipc::Service>()
            .expect("create link node");
        let announcements = Rc::new(RefCell::new(Vec::new()));
        let backend = BackendStub {
            announcements: announcements.clone(),
        };
        let mut link = Link::new(link_node, backend);
        link.discover().expect("initial discovery");
        assert!(link.bridges().contains(&absent_hash));
        assert!(link.bridges().contains(&damaged_hash));
        assert_eq!(announcements.borrow().len(), 2);
        announcements.borrow_mut().clear();

        drop(absent);
        let added = app_node
            .service_builder(&generate_service_name())
            .event()
            .create()
            .expect("create service");
        let added_hash = *added.service_hash();
        let damaged_config = CorruptedStaticConfig::new(&config, &damaged_hash);
        assert_eq!(link.discover(), Err(DiscoveryError::LocalDiscovery));
        // Bridges outlive the local update. Check its export records independently.
        let exported: Vec<_> = link
            .state
            .exported()
            .map(|entry| entry.description.hash())
            .collect();
        assert!(exported.contains(&absent_hash));
        assert!(exported.contains(&damaged_hash));
        assert!(link.bridges().contains(&absent_hash));
        assert!(link.bridges().contains(&damaged_hash));
        assert!(!link.bridges().contains(&added_hash));
        assert!(announcements.borrow().is_empty());

        drop(damaged_config);
        link.discover().expect("recovered discovery");
        assert!(!link.bridges().contains(&absent_hash));
        assert!(link.bridges().contains(&damaged_hash));
        assert!(link.bridges().contains(&added_hash));
        assert_eq!(
            *announcements.borrow(),
            vec![(true, added_hash), (false, absent_hash)]
        );
        announcements.borrow_mut().clear();
        link.discover().expect("stable discovery");
        assert!(announcements.borrow().is_empty());
    }
}
