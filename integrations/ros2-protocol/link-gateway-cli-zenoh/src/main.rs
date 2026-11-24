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

mod cli;
mod gateway;
mod wake;

use clap::Parser;
use iceoryx2::prelude::*;
use iceoryx2_cli::install_panic_handlers;
use iceoryx2_log::{LogLevel, fail, info, set_log_level_from_env_or};

use cli::Cli;
use gateway::{ZenohGateway, create_gateway, spin};
use wake::WakeSources;

const ORIGIN: &str = "iox2-link-gateway-rmw_zenoh";

fn main() -> anyhow::Result<()> {
    install_panic_handlers!();
    set_log_level_from_env_or(LogLevel::Info);
    let cli = Cli::parse();

    info!(from ORIGIN, "Starting iox2-link-gateway-rmw_zenoh v{}", env!("CARGO_PKG_VERSION"));

    let iceoryx_config = iceoryx2::config::Config::global_config();
    let mut gateway = create_gateway(&cli, iceoryx_config)?;
    let wake_sources = WakeSources::new(&cli, &mut gateway)?;

    info!(from ORIGIN, "Gateway started, Ctrl-C to stop");
    run(gateway, wake_sources)?;
    info!(from ORIGIN, "Gateway stopped");
    Ok(())
}

fn run(mut gateway: ZenohGateway, wake_sources: WakeSources) -> anyhow::Result<()> {
    let node = fail!(
        from ORIGIN,
        when NodeBuilder::new().create::<ipc::Service>(),
        "Failed to create node"
    );
    let waitset = fail!(
        from ORIGIN,
        when node.waitset_builder().create(),
        "Failed to create the wait set"
    );
    let _attached = fail!(
        from ORIGIN,
        when wake_sources.attach(&waitset),
        "Failed to attach the wake sources"
    );

    spin(&mut gateway);

    fail!(
        from ORIGIN,
        when waitset.wait_and_process(|_| {
            wake_sources.drain();
            spin(&mut gateway);
            CallbackProgression::Continue
        }),
        "The waitset failed"
    );
    Ok(())
}
