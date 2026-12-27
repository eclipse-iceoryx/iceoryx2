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

use std::path::Path;

use iceoryx2::prelude::*;
use iceoryx2_integrations_ros2_protocol_link_adapter_zenoh::{
    Config as AdapterConfig, MirroredHeader, PassthroughTranslator, PrefixMapping, RmwZenohAdapter,
};
use iceoryx2_link::Link;
use iceoryx2_link_backend::AllowList;
use iceoryx2_link_gateway::Gateway;
use iceoryx2_log::{fail, info, warn};

use crate::ORIGIN;
use crate::cli::Cli;

/// The keys of rmw_zenoh_cpp's session config that differ from zenoh's
/// defaults, timestamping aside.
const RMW_ZENOH_SESSION_CONFIG: [(&str, &str); 19] = [
    ("adminspace/enabled", "true"),
    ("connect/endpoints", r#"["tcp/localhost:7447"]"#),
    ("listen/endpoints", r#"["tcp/localhost:0"]"#),
    ("queries_default_timeout", "600000"),
    (
        "scouting/gossip/autoconnect",
        r#"{ router: [], peer: ["router", "peer"] }"#,
    ),
    (
        "scouting/gossip/autoconnect_strategy",
        r#"{ peer: { to_router: "always", to_peer: "greater-zid" } }"#,
    ),
    (
        "scouting/gossip/target",
        r#"{ router: ["router", "peer"], peer: ["router"] }"#,
    ),
    (
        "scouting/multicast/autoconnect_strategy",
        r#"{ peer: { to_router: "always", to_peer: "greater-zid" } }"#,
    ),
    ("scouting/multicast/enabled", "false"),
    ("transport/link/tx/keep_alive", "2"),
    ("transport/link/tx/lease", "60000"),
    (
        "transport/link/tx/queue/congestion_control/block/wait_before_close",
        "60000000",
    ),
    ("transport/shared_memory/enabled", "false"),
    (
        "transport/shared_memory/transport_optimization/message_size_threshold",
        "512",
    ),
    (
        "transport/shared_memory/transport_optimization/pool_size",
        "50331648",
    ),
    ("transport/unicast/accept_pending", "10000"),
    ("transport/unicast/accept_timeout", "60000"),
    ("transport/unicast/max_sessions", "10000"),
    ("transport/unicast/open_timeout", "60000"),
];

/// Zenoh refuses the history cache of a best effort publisher without
/// timestamping, so it is enabled on any config.
const TIMESTAMPING: (&str, &str) = ("timestamping/enabled", "true");

pub type ZenohGateway =
    Link<ipc::Service, Gateway<RmwZenohAdapter, PrefixMapping, PassthroughTranslator>>;

pub fn create_gateway(
    cli: &Cli,
    iceoryx_config: &iceoryx2::config::Config,
) -> anyhow::Result<ZenohGateway> {
    let zenoh_config = fail!(
        from ORIGIN,
        when zenoh_config(cli.zenoh_config.as_deref()),
        "Failed to load the zenoh config"
    );
    let node = fail!(
        from ORIGIN,
        when NodeBuilder::new().config(iceoryx_config).create::<ipc::Service>(),
        "Failed to create the gateway's node"
    );
    let adapter = fail!(
        from ORIGIN,
        when RmwZenohAdapter::create(zenoh_config, &AdapterConfig::from_env()),
        "Failed to create the rmw_zenoh adapter"
    );
    if !adapter.is_connected_to_router() {
        warn!(
            from ORIGIN,
            "No zenoh router is reachable, the gateway joins the ROS 2 graph once one runs"
        );
    }
    let allowlist = if cli.allow.is_empty() {
        AllowList::all()
    } else {
        AllowList::new(&cli.allow)
    };
    let header = if cli.ros_header {
        MirroredHeader::RosHeader
    } else {
        MirroredHeader::None
    };
    let translator = PassthroughTranslator::new(&adapter, header);
    let mapping = PrefixMapping::new(allowlist, iceoryx_config.clone());
    let mut gateway = Link::new(node, Gateway::new(adapter, mapping, translator));
    if cli.monitor {
        info!(from ORIGIN, "Monitoring what the bridges move");
        gateway = gateway.with_monitoring();
    }
    if cli.notify {
        info!(from ORIGIN, "Notifying the event service named after each service with delivered samples");
        gateway = gateway.with_notifications();
    }
    Ok(gateway)
}

pub fn spin(gateway: &mut ZenohGateway) {
    if let Err(error) = gateway.discover() {
        warn!(from ORIGIN, "Discovery failed: {}", error);
    }
    if let Err(error) = gateway.propagate() {
        warn!(from ORIGIN, "Propagation failed: {}", error);
    }
}

fn zenoh_config(path: Option<&Path>) -> anyhow::Result<zenoh::Config> {
    let (mut config, settings) = match path {
        Some(path) => {
            info!(from ORIGIN, "Loading the zenoh config from {:?}", path);
            let config = fail!(
                from ORIGIN,
                when zenoh::Config::from_file(path).map_err(anyhow::Error::from_boxed),
                "Failed to read the zenoh config file {:?}", path
            );
            (config, &[][..])
        }
        None => {
            info!(from ORIGIN, "Using the session config of rmw_zenoh_cpp");
            (zenoh::Config::default(), &RMW_ZENOH_SESSION_CONFIG[..])
        }
    };
    for (key, value) in settings.iter().chain([&TIMESTAMPING]) {
        fail!(
            from ORIGIN,
            when config.insert_json5(key, value).map_err(anyhow::Error::from_boxed),
            "Failed to set {} to {} in the zenoh config", key, value
        );
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    use iceoryx2_bb_testing::assert_that;

    const TIMESTAMPING_OFF: &str = "{ timestamping: { enabled: false } }";

    #[test]
    fn the_default_config_takes_every_key() {
        assert_that!(zenoh_config(None).is_ok(), eq true);
    }

    #[test]
    fn a_config_file_gets_timestamping_enabled() {
        let path = std::env::temp_dir().join(format!("zenoh-config-{}.json5", std::process::id()));
        std::fs::write(&path, TIMESTAMPING_OFF).expect("the config file is written");

        let config = zenoh_config(Some(&path));
        std::fs::remove_file(&path).expect("the config file is removed");

        let enabled = config
            .expect("the config file loads")
            .get_json(TIMESTAMPING.0)
            .expect("timestamping is set");
        assert_that!(enabled, eq TIMESTAMPING.1.to_string());
    }
}
