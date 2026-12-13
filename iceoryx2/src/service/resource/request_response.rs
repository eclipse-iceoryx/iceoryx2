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

use crate::node::SharedNode;
use crate::service::resource::{RemoveStaleResourcesError, ServiceResource};
use crate::service::{self};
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
#[path = "request_response_flatbuffer.rs"]
mod request_response_flatbuffer;

#[cfg(feature = "flatbuffers")]
pub(crate) const REQUEST_TYPE_DEFINITION: FileName =
    unsafe { FileName::new_unchecked_const(b"request") };
#[cfg(feature = "flatbuffers")]
pub(crate) const RESPONSE_TYPE_DEFINITION: FileName =
    unsafe { FileName::new_unchecked_const(b"response") };

pub struct RequestResponseResourceConfig<ServiceType: service::Service> {
    #[cfg(feature = "flatbuffers")]
    pub(crate) request_type_definition: Option<TypeDefinition>,
    #[cfg(feature = "flatbuffers")]
    pub(crate) response_type_definition: Option<TypeDefinition>,
    #[cfg(feature = "flatbuffers")]
    pub(crate) request_flatbuffer_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
    #[cfg(feature = "flatbuffers")]
    pub(crate) response_flatbuffer_schema_compatibility_check: FlatbufferSchemaCompatibilityCheck,
    #[cfg_attr(not(feature = "flatbuffers"), allow(dead_code))]
    pub(crate) shared_node: SharedNode<ServiceType>,
}

#[derive(Debug)]
pub struct RequestResponseResources<ServiceType: service::Service> {
    #[cfg(feature = "flatbuffers")]
    flatbuffer: request_response_flatbuffer::FlatbufferState<ServiceType>,
    path_hint: Option<Path>,
    has_ownership: AtomicBool,
    #[cfg(not(feature = "flatbuffers"))]
    _service: core::marker::PhantomData<ServiceType>,
}

impl<ServiceType: service::Service> Abandonable for RequestResponseResources<ServiceType> {
    unsafe fn abandon_in_place(mut this: core::ptr::NonNull<Self>) {
        let this = unsafe { this.as_mut() };
        this.has_ownership.store(false, Ordering::Relaxed);

        #[cfg(feature = "flatbuffers")]
        this.flatbuffer.abandon_in_place();
    }
}

impl<ServiceType: service::Service> Drop for RequestResponseResources<ServiceType> {
    fn drop(&mut self) {
        if let Some(path_hint) = &self.path_hint {
            #[cfg(feature = "flatbuffers")]
            self.flatbuffer.drop_storage();

            if self.has_ownership.load(Ordering::Relaxed)
                && let Err(e) =
                    <ServiceType::StaticStorage as NamedConceptMgmt>::remove_path_hint(path_hint)
            {
                warn!(from self,
                    "Failed to remove resource directory: \"{path_hint}\". [{e:?}]")
            }
        }
    }
}

impl<ServiceType: service::Service> ServiceResource for RequestResponseResources<ServiceType> {
    type Config = RequestResponseResourceConfig<ServiceType>;

    fn acquire_ownership(&self) {
        self.has_ownership.store(true, Ordering::Relaxed);
        #[cfg(feature = "flatbuffers")]
        self.flatbuffer.acquire_ownership();
    }

    fn create(
        static_config: &service::static_config::StaticConfig,
        resource_config: &Self::Config,
    ) -> Result<Self, service::builder::ServiceCreateError> {
        #[cfg(feature = "flatbuffers")]
        let (flatbuffer, path_hint) =
            request_response_flatbuffer::create(resource_config, static_config)?;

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
        static_config: &service::static_config::StaticConfig,
        resource_config: &Self::Config,
    ) -> Result<Self, service::builder::ServiceOpenError> {
        #[cfg(feature = "flatbuffers")]
        let (flatbuffer, path_hint) =
            request_response_flatbuffer::open(resource_config, static_config)?;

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
        static_config: &service::static_config::StaticConfig,
    ) -> Result<(), RemoveStaleResourcesError> {
        #[cfg(feature = "flatbuffers")]
        request_response_flatbuffer::remove_stale_resources::<ServiceType>(config, static_config)?;

        #[cfg(not(feature = "flatbuffers"))]
        let _ = (config, static_config);

        Ok(())
    }
}

impl<ServiceType: service::Service> RequestResponseResources<ServiceType> {
    #[cfg(feature = "flatbuffers")]
    pub fn request_type_definition(&self) -> Option<&ServiceType::StaticStorage> {
        self.flatbuffer.request_type_definition()
    }

    #[cfg(feature = "flatbuffers")]
    pub fn response_type_definition(&self) -> Option<&ServiceType::StaticStorage> {
        self.flatbuffer.response_type_definition()
    }
}
