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

use clap::Parser;
use clap::Subcommand;
use std::path::PathBuf;

use iceoryx2_bb_elementary::package_version::PackageVersion;
use iceoryx2_cli::help_template;

#[derive(Parser)]
#[command(
    name = "iox2 config",
    bin_name = "iox2 config",
    about = "Query information about iceoryx2 configuration",
    long_about = None,
    version = PackageVersion::get_str(),
    disable_help_subcommand = true,
    arg_required_else_help = false,
    help_template = help_template().with_subcommands().build(),
)]
pub struct Cli {
    #[clap(subcommand)]
    pub action: Option<Action>,
}

#[derive(Subcommand)]
pub enum ShowSubcommand {
    #[clap(
        about = "Show the system-wide configuration",
        help_template = help_template().build()
    )]
    System,
    #[clap(
        about = "Show the currently loaded configuration",
        help_template = help_template().build()
    )]
    Current,
}

#[derive(Subcommand)]
pub enum GenerateSubcommand {
    #[clap(
        about = "Generate a local configuration file",
        help_template = help_template().build()
    )]
    Local,
    #[clap(
        about = "Generate a global configuration file",
        help_template = help_template().build()
    )]
    Global,
}

#[derive(Subcommand)]
pub enum Action {
    #[clap(
        about = "Show the currently used configuration",
        subcommand_required = true,
        arg_required_else_help = true,
        help_template = help_template().with_subcommands().build()
    )]
    Show {
        #[clap(subcommand)]
        config: ShowSubcommand,
    },
    #[clap(
        about = "Generate a default configuration file",
        subcommand_required = true,
        arg_required_else_help = true,
        help_template = help_template().with_subcommands().build()
    )]
    Generate {
        #[clap(subcommand)]
        config: GenerateSubcommand,
        #[clap(
            short,
            long,
            global = true,
            help = "Force overwrite existing configuration file"
        )]
        force: bool,
    },
    #[clap(
        about = "Explain the configuration parameters and their descriptions",
        help_template = help_template().build()
    )]
    Explain,
    #[clap(
        about = "Validate a configuration file for syntax, unknown keys, and semantic errors",
        help_template = help_template().build()
    )]
    Validate {
        #[clap(
            help = "Path to the configuration file to validate (defaults to the active config file)"
        )]
        path: Option<PathBuf>,
        #[clap(
            long,
            help = "Allow unknown configuration keys instead of failing validation"
        )]
        allow_unknown_keys: bool,
    },
}
