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

use std::path::PathBuf;

use clap::Parser;
use iceoryx2_cli::help_template;

#[derive(Parser)]
#[command(
    name = "iox2 link gateway rmw_zenoh",
    bin_name = "iox2 link gateway rmw_zenoh",
    about = "Launch an iceoryx2 gateway to ROS 2 on rmw_zenoh.",
    long_about = None,
    version = env!("CARGO_PKG_VERSION"),
    help_template = help_template().build(),
)]
pub struct Cli {
    #[clap(
        short,
        long,
        value_name = "PATH",
        env = "ZENOH_SESSION_CONFIG_URI",
        help = "Path to a zenoh configuration file. The gateway enables timestamping on top, \
                which it needs. When omitted, the gateway uses the session config of \
                rmw_zenoh_cpp."
    )]
    pub zenoh_config: Option<PathBuf>,

    #[clap(
        long = "allow",
        short = 'a',
        value_name = "PATTERN",
        action = clap::ArgAction::Append,
        help = "Bridge the ROS 2 topics and services whose names, with the leading '/', match \
                this wildcard pattern. '*' matches zero or more characters and '?' matches \
                one. Repeatable. When omitted, the gateway attempts to bridge all topics \
                except /rosout and /parameter_events, and all services except the parameter \
                and type description services."
    )]
    pub allow: Vec<String>,

    #[clap(
        long,
        help = "Create the services mirroring ROS 2 topics with the RosHeader user header. \
                It carries the sequence number, source timestamp and gid of each sample."
    )]
    pub ros_header: bool,

    #[clap(
        long,
        value_name = "RATE",
        value_parser = clap::value_parser!(u64).range(1..),
        help = "Wake the gateway every RATE milliseconds. Defaults to 100 when neither \
                --reactive nor --listener is given."
    )]
    pub poll: Option<u64>,

    #[clap(long, help = "Wake the gateway when ROS 2 has new data or endpoints.")]
    pub reactive: bool,

    #[clap(
        long,
        help = "Notify the event service named after a service whenever samples from ROS 2 \
                were delivered to it."
    )]
    pub notify: bool,

    #[clap(
        long,
        value_name = "EVENT_SERVICE",
        help = "Wake the gateway when this iceoryx2 event service is notified. Repeatable."
    )]
    pub listener: Vec<String>,

    #[clap(
        long,
        help = "Report what every bridge moved after each propagation at trace log level."
    )]
    pub monitor: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    use iceoryx2_bb_testing::assert_that;

    #[test]
    fn a_poll_rate_of_zero_is_rejected() {
        assert_that!(Cli::try_parse_from(["gateway", "--poll", "0"]).is_err(), eq true);
        assert_that!(Cli::try_parse_from(["gateway", "--poll", "1"]).is_ok(), eq true);
    }
}
