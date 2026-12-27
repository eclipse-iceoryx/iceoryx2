// Copyright (c) 2024 Contributors to the Eclipse Foundation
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

use core::fmt::Debug;

use alloc::sync::Arc;
use iceoryx2_bb_elementary_traits::zero_copy_send::ZeroCopySend;
use iceoryx2_cal::clock::simulation_clock::SimulationClockState;

use crate::identifiers::{UniqueListenerId, UniqueNodeId, UniqueServiceId};
use crate::name_generator::internal::NameGeneratorResources;
use crate::node::global_management_segment::GlobalManagementSegment;
use crate::node::{Node, NodeListFailure, NodeState};
use crate::prelude::MessagingPattern;
use crate::service::dynamic_config::DynamicConfig;
use crate::service::service_hash::ServiceHash;
use crate::service::static_config;
use crate::unique_id_generator::internal::UniqueIdGeneratorResources;
use crate::waitset::WaitSetBuilder;
use crate::{
    config::Config,
    prelude::{NodeName, ServiceName},
    service::static_config::message_type_details::{TypeDetail, TypeName, TypeVariant},
};
use alloc::format;
use alloc::string::ToString;
use iceoryx2_bb_container::string::String;
use iceoryx2_bb_elementary::math::ToB64;
use iceoryx2_bb_posix::directory::Directory;
use iceoryx2_bb_posix::file_type::FileType;
use iceoryx2_bb_posix::unique_system_id::UniqueSystemId;
use iceoryx2_bb_posix::{config::TEST_DIRECTORY, testing::*};
use iceoryx2_bb_system_types::file_name::*;
use iceoryx2_cal::clock::posix::PosixClock;
use iceoryx2_cal::clock::{Clock, ClockBuilder};
use iceoryx2_cal::dynamic_storage::DynamicStorage;
use iceoryx2_cal::event::NamedConceptMgmt;
use iceoryx2_cal::named_concept::{NamedConceptDoesExistError, NamedConceptRemoveError};
use iceoryx2_cal::static_storage::StaticStorageCreateError;

pub mod ipc_testable_simulated_clock;

pub fn dynamic_config_storage_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::DynamicStorage<DynamicConfig<Service::Bag>> as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::dynamic_config_storage_config::<Service>(global_config)
}

pub fn static_config_storage_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::StaticStorage as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::static_config_storage_config::<Service>(global_config)
}

pub fn clock_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::Clock as Clock<Service::Event>>::Configuration {
    crate::service::config_scheme::clock_config::<Service>(global_config)
}

pub fn simulation_clock_state_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::DynamicStorage<SimulationClockState> as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::simulation_clock_state_config::<Service>(global_config)
}

pub fn connection_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::Connection as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::connection_config::<Service>(global_config)
}

pub fn event_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::Event as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::event_config::<Service>(global_config)
}

pub fn data_segment_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::SharedMemory as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::data_segment_config::<Service>(global_config)
}

pub fn resizable_data_segment_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::ResizableSharedMemory as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::resizable_data_segment_config::<Service>(global_config)
}

pub fn node_monitoring_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::Monitoring as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::node_monitoring_config::<Service>(global_config)
}

pub fn node_details_path(
    global_config: &Config,
    node_id: &UniqueNodeId,
) -> iceoryx2_bb_system_types::path::Path {
    crate::service::config_scheme::node_details_path(global_config, node_id)
}

pub fn node_details_config<Service: crate::service::Service>(
    global_config: &Config,
    node_id: &UniqueNodeId,
) -> <Service::StaticStorage as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::node_details_config::<Service>(global_config, node_id)
}

pub fn port_tag_config<Service: crate::service::Service>(
    global_config: &Config,
    node_id: &UniqueNodeId,
) -> <Service::StaticStorage as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::port_tag_config::<Service>(global_config, node_id)
}

pub fn service_tag_config<Service: crate::service::Service>(
    global_config: &Config,
    node_id: &UniqueNodeId,
) -> <Service::StaticStorage as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::service_tag_config::<Service>(global_config, node_id)
}

pub fn blackboard_mgmt_config<
    Service: crate::service::Service,
    T: ZeroCopySend + Send + Sync + Debug + 'static,
>(
    global_config: &Config,
) -> <Service::BlackboardMgmt<T> as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::blackboard_mgmt_config::<Service, T>(global_config)
}

pub fn blackboard_data_config<Service: crate::service::Service>(
    global_config: &Config,
) -> <Service::BlackboardPayload as NamedConceptMgmt>::Configuration {
    crate::service::config_scheme::blackboard_data_config::<Service>(global_config)
}

pub fn static_config_name(service_hash: &ServiceHash) -> FileName {
    crate::service::naming_scheme::static_config_name(service_hash)
}

pub fn dynamic_config_name(service_id: UniqueServiceId) -> FileName {
    crate::service::naming_scheme::dynamic_config_name(service_id)
}

pub fn event_concept_name(listener_id: &UniqueListenerId) -> FileName {
    crate::service::naming_scheme::event_concept_name(listener_id)
}

pub fn connection_name(sender_port_id: u128, receiver_port_id: u128) -> FileName {
    crate::service::naming_scheme::connection_name(sender_port_id, receiver_port_id)
}

pub fn data_segment_name(port_id_value: u128) -> FileName {
    crate::service::naming_scheme::data_segment_name(port_id_value)
}

pub fn blackboard_name(service_id: UniqueServiceId) -> FileName {
    crate::service::naming_scheme::blackboard_name(service_id)
}

pub fn generate_service_name() -> ServiceName {
    ServiceName::new(&format!("tests_{}", UniqueSystemId::new().unwrap().value())).unwrap()
}

pub fn generate_node_name() -> NodeName {
    NodeName::new(&format!("tests_{}", UniqueSystemId::new().unwrap().value())).unwrap()
}

pub fn generate_isolated_config() -> Config {
    create_test_directory();

    let mut prefix = FileName::new(b"test_prefix_").unwrap();
    prefix
        .push_bytes(
            UniqueSystemId::new()
                .unwrap()
                .value()
                .to_b64()
                .to_lowercase()
                .as_bytes(),
        )
        .unwrap();

    let mut config = Config::default();
    config.global.set_root_path(&TEST_DIRECTORY);
    config.global.prefix = prefix;

    config
}

pub fn create_custom_type_detail(
    variant: TypeVariant,
    type_name: TypeName,
    size: usize,
    alignment: usize,
) -> TypeDetail {
    TypeDetail {
        variant,
        type_name,
        size,
        alignment,
    }
}

pub fn type_detail_set_size(v: &mut TypeDetail, value: usize) {
    v.size = value;
}

pub fn type_detail_set_alignment(v: &mut TypeDetail, value: usize) {
    v.alignment = value;
}

pub fn type_detail_set_name(v: &mut TypeDetail, value: TypeName) {
    v.type_name = value;
}

pub fn type_detail_set_variant(v: &mut TypeDetail, value: TypeVariant) {
    v.variant = value;
}

pub fn create_service_tag<S: crate::service::Service>(
    node: &Node<S>,
    service_hash: &ServiceHash,
) -> Result<Option<S::StaticStorage>, StaticStorageCreateError> {
    node.shared
        .create_service_tag("Testing", "Failed to create test service tag", service_hash)
}

pub fn does_service_tag_exist<S: crate::service::Service>(
    service_hash: &ServiceHash,
    config: &Config,
    node_id: &UniqueNodeId,
) -> Result<bool, NamedConceptDoesExistError> {
    <S::StaticStorage as NamedConceptMgmt>::does_exist_cfg(
        &service_hash.0.into(),
        &service_tag_config::<S>(config, node_id),
    )
}

pub fn create_port_tag<S: crate::service::Service>(
    node: &Node<S>,
    port_id: u128,
) -> Result<S::StaticStorage, StaticStorageCreateError> {
    node.shared
        .create_port_tag("Testing", "Failed to create test port tag", port_id)
}

pub fn does_port_tag_exist<S: crate::service::Service>(
    port_id: u128,
    config: &Config,
    node_id: &UniqueNodeId,
) -> Result<bool, NamedConceptDoesExistError> {
    let name = FileName::new(port_id.to_string().as_bytes())
        .expect("A number is always a valid file name.");

    <S::StaticStorage as NamedConceptMgmt>::does_exist_cfg(
        &name,
        &port_tag_config::<S>(config, node_id),
    )
}

pub fn get_node_state<S: crate::service::Service>(
    node_id: &UniqueNodeId,
    config: &Config,
) -> Result<Option<NodeState<S>>, NodeListFailure> {
    NodeState::new(node_id, config)
}

pub fn generate_service_hash<S: crate::service::Service>(
    service_name: &ServiceName,
    messaging_pattern: MessagingPattern,
) -> ServiceHash {
    ServiceHash::new::<S::ServiceNameHasher>(service_name, messaging_pattern)
}

/// # Safety
///
/// * It must be ensured that !NO! other process is running currently using the
///   same iceoryx2 domain.
///
pub unsafe fn remove_global_mgmt_segment<S: crate::service::Service>(
    config: &Config,
) -> Result<bool, NamedConceptRemoveError> {
    unsafe { GlobalManagementSegment::<S>::remove(config) }
}

pub fn do_stale_node_resources_exist<S: crate::service::Service>(
    config: &Config,
    node_id: UniqueNodeId,
) -> bool {
    let details_path = node_details_path(config, &node_id);
    Directory::does_exist(&details_path).unwrap()
}

pub fn do_blackboard_resources_exist<S: crate::service::Service>(
    config: &Config,
    service_id: UniqueServiceId,
    static_config: &static_config::blackboard::StaticConfig,
) -> bool {
    let blackboard_name = crate::service::naming_scheme::blackboard_name(service_id);
    let blackboard_payload_config =
        crate::service::config_scheme::blackboard_data_config::<S>(config);
    if <S::BlackboardPayload as NamedConceptMgmt>::does_exist_cfg(
        &blackboard_name,
        &blackboard_payload_config,
    )
    .unwrap()
    {
        return true;
    }

    let mut blackboard_mgmt_config =
        crate::service::config_scheme::blackboard_mgmt_config::<S, u64>(config);
    // Safe since the same type name is set when creating the BlackboardMgmt in
    // Creator::create_impl so we can safely remove the concept.
    unsafe {
        <S::BlackboardMgmt<u64> as DynamicStorage<u64>>::__internal_set_type_name_in_config(
            &mut blackboard_mgmt_config,
            static_config.type_details.type_name.as_str(),
        )
    };
    <S::BlackboardMgmt<u64> as NamedConceptMgmt>::does_exist_cfg(
        &blackboard_name,
        &blackboard_mgmt_config,
    )
    .unwrap()
}

pub unsafe fn remove_dynamic_config<S: crate::service::Service>(
    config: &Config,
    service_id: UniqueServiceId,
) {
    let segment_name = dynamic_config_name(service_id);
    let dyn_conf = dynamic_config_storage_config::<S>(config);

    unsafe {
        <S::DynamicStorage<DynamicConfig<S::Bag>> as NamedConceptMgmt>::remove_cfg(
            &segment_name,
            &dyn_conf,
        )
        .unwrap()
    };
}

unsafe fn remove_all_concept_resources<Concept: NamedConceptMgmt>(config: &Concept::Configuration) {
    for entry in Concept::list_cfg(config).unwrap() {
        unsafe { Concept::remove_cfg(&entry, config).unwrap() };
    }
}

fn remove_all_node_resource_directories(global_config: &Config) {
    let node_resource_path = crate::config::internal::dirs::node_dir_hint(global_config);
    let node_resource_dir = Directory::new(&node_resource_path);
    if let Ok(dir) = node_resource_dir {
        for entry in dir.contents().unwrap() {
            if entry.metadata().file_type() == FileType::Directory
                && entry
                    .name()
                    .to_string()
                    .starts_with(&global_config.global.prefix.to_string())
            {
                let mut entry_path = node_resource_path;
                entry_path.add_path_entry(&entry.name().into()).unwrap();
                Directory::remove(&entry_path).unwrap();
            }
        }
    }
}

pub unsafe fn remove_all_resources<S: crate::service::Service>(global_config: &Config) {
    <S::UniqueId as UniqueIdGeneratorResources>::remove_resources(global_config);
    <S::NameGenerator as NameGeneratorResources>::remove_resources(global_config);

    let c = dynamic_config_storage_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::DynamicStorage<DynamicConfig<S::Bag>>>(&c) };

    let c = static_config_storage_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::StaticStorage>(&c) };

    let c = connection_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::Connection>(&c) };

    let c = event_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::Event>(&c) };

    let c = data_segment_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::SharedMemory>(&c) };

    let c = resizable_data_segment_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::ResizableSharedMemory>(&c) };

    let c = node_monitoring_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::Monitoring>(&c) };

    let c = blackboard_mgmt_config::<S, ()>(global_config);
    unsafe { remove_all_concept_resources::<S::BlackboardMgmt<()>>(&c) };

    let c = blackboard_data_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::BlackboardPayload>(&c) };

    let c = simulation_clock_state_config::<S>(global_config);
    unsafe { remove_all_concept_resources::<S::DynamicStorage<SimulationClockState>>(&c) };

    remove_all_node_resource_directories(global_config);
}

fn create_clock<C: Clock<iceoryx2_cal::event::InternalStubEvent>>() -> C {
    let name = generate_file_path().file_name();
    C::Builder::new(&name).open_clock().unwrap()
}

pub fn create_posix_clock_based_waitset_builder<S: crate::service::Service>() -> WaitSetBuilder<S> {
    let clock = Arc::new(create_clock::<
        PosixClock<iceoryx2_cal::event::InternalStubEvent>,
    >());
    WaitSetBuilder::<S>::new(clock)
}
