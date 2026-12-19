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

extern crate alloc;

use crate::node::SharedNode;
use crate::service;
use crate::service::resource::{RemoveStaleResourcesError, ServiceResource};
use iceoryx2_bb_concurrency::atomic::{AtomicBool, Ordering};
use iceoryx2_bb_elementary_traits::testing::abandonable::Abandonable;
use iceoryx2_bb_system_types::path::Path;
use iceoryx2_cal::event::NamedConceptMgmt;
use iceoryx2_log::warn;
#[cfg(feature = "flatbuffers")]
use {
    crate::service::resource::flatbuffer_schema_source::FlatbufferSchemaCompatibilityCheck,
    crate::service::resource::type_definition::TypeDefinition,
    iceoryx2_bb_system_types::file_name::FileName,
};

#[cfg(feature = "flatbuffers")]
#[path = "publish_subscribe_flatbuffer.rs"]
mod publish_subscribe_flatbuffer;

#[cfg(feature = "flatbuffers")]
pub(crate) const PAYLOAD_TYPE_DEFINITION: FileName =
    unsafe { FileName::new_unchecked_const(b"payload") };

pub struct PublishSubscribeResourceConfig<ServiceType: service::Service> {
    #[cfg(feature = "flatbuffers")]
    pub(crate) type_definition: Option<TypeDefinition>,
    #[cfg_attr(not(feature = "flatbuffers"), allow(dead_code))]
    pub(crate) shared_node: SharedNode<ServiceType>,
    #[cfg(feature = "flatbuffers")]
    pub(crate) flatbuffer_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
}

#[derive(Debug)]
pub struct PublishSubscribeResources<ServiceType: service::Service> {
    #[cfg(feature = "flatbuffers")]
    flatbuffer: publish_subscribe_flatbuffer::FlatbufferState<ServiceType>,
    path_hint: Option<Path>,
    has_ownership: AtomicBool,
    #[cfg(not(feature = "flatbuffers"))]
    _service: core::marker::PhantomData<ServiceType>,
}

impl<ServiceType: service::Service> Abandonable for PublishSubscribeResources<ServiceType> {
    unsafe fn abandon_in_place(mut this: core::ptr::NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        this.has_ownership.store(false, Ordering::Relaxed);

        #[cfg(feature = "flatbuffers")]
        this.flatbuffer.abandon_in_place();
    }
}

impl<ServiceType: service::Service> Drop for PublishSubscribeResources<ServiceType> {
    fn drop(&mut self) {
        if let Some(path_hint) = &self.path_hint {
            #[cfg(feature = "flatbuffers")]
            self.flatbuffer.drop_storage();
            if self.has_ownership.load(Ordering::Relaxed)
                && let Err(e) =
                    <ServiceType::StaticStorage as NamedConceptMgmt>::remove_path_hint(path_hint)
            {
                warn!(from self,
                        "Failed to remove the resource directory: \"{path_hint}\". [{e:?}]");
            }
        }
    }
}

impl<ServiceType: service::Service> ServiceResource for PublishSubscribeResources<ServiceType> {
    type Config = PublishSubscribeResourceConfig<ServiceType>;

    fn acquire_ownership(&self) {
        self.has_ownership.store(true, Ordering::Relaxed);
        #[cfg(feature = "flatbuffers")]
        self.flatbuffer.acquire_ownership();
    }

    fn create(
        static_config: &crate::service::static_config::StaticConfig,
        resource_config: &Self::Config,
    ) -> Result<Self, crate::service::builder::ServiceCreateError> {
        #[cfg(feature = "flatbuffers")]
        let (flatbuffer, path_hint) =
            publish_subscribe_flatbuffer::create(resource_config, static_config)?;

        #[cfg(not(feature = "flatbuffers"))]
        let path_hint: Option<Path> = {
            let _ = (static_config, resource_config);
            None
        };

        Ok(Self {
            #[cfg(feature = "flatbuffers")]
            flatbuffer,
            path_hint,
            has_ownership: AtomicBool::new(false),
            #[cfg(not(feature = "flatbuffers"))]
            _service: core::marker::PhantomData,
        })
    }

    fn open(
        static_config: &crate::service::static_config::StaticConfig,
        resource_config: &Self::Config,
    ) -> Result<Self, crate::service::builder::ServiceOpenError> {
        #[cfg(feature = "flatbuffers")]
        let (flatbuffer, path_hint) =
            publish_subscribe_flatbuffer::open(resource_config, static_config)?;

        #[cfg(not(feature = "flatbuffers"))]
        let path_hint: Option<Path> = {
            let _ = (static_config, resource_config);
            None
        };

        Ok(Self {
            #[cfg(feature = "flatbuffers")]
            flatbuffer,
            path_hint,
            has_ownership: AtomicBool::new(false),
            #[cfg(not(feature = "flatbuffers"))]
            _service: core::marker::PhantomData,
        })
    }

    unsafe fn remove_stale_resources(
        config: &crate::config::Config,
        static_config: &crate::service::static_config::StaticConfig,
    ) -> Result<(), RemoveStaleResourcesError> {
        #[cfg(feature = "flatbuffers")]
        publish_subscribe_flatbuffer::remove_stale_resources::<ServiceType>(config, static_config)?;

        #[cfg(not(feature = "flatbuffers"))]
        let _ = (config, static_config);

        Ok(())
    }
}

impl<ServiceType: service::Service> PublishSubscribeResources<ServiceType> {
    #[cfg(feature = "flatbuffers")]
    pub fn type_definition(&self) -> Option<&ServiceType::StaticStorage> {
        self.flatbuffer.type_definition()
    }
}
