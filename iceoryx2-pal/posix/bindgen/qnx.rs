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

extern crate bindgen;
extern crate cc;

use std::env;

/// Must match the 'FD_SETSIZE' defined for QNX in 'src/c/posix.h', which the
/// generated bindings use. 'socket_macros.c' does not include that header.
const FD_SETSIZE: &str = "1024";

pub fn configure_cargo() {
    println!("cargo:rustc-link-lib=socket");
}

/// Without this, the 'cc' crate does not know a C compiler for the QNX
/// targets and silently compiles 'socket_macros.c' with the host compiler.
/// The resulting object file has the host architecture and the final link
/// fails as soon as one of the socket macro helpers is used. An explicit
/// 'CC_<target>' or 'CC' environment variable still takes precedence.
pub fn configure_c_compiler(build: &mut cc::Build) {
    build.define("FD_SETSIZE", FD_SETSIZE);

    let target = env::var("TARGET").unwrap();
    let target_underscore = target.replace('-', "_");
    if env::var(format!("CC_{target}")).is_ok()
        || env::var(format!("CC_{target_underscore}")).is_ok()
        || env::var("TARGET_CC").is_ok()
        || env::var("CC").is_ok()
    {
        return;
    }

    let variant = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "gcc_ntoaarch64le",
        "x86_64" => "gcc_ntox86_64",
        arch => panic!("Unsupported QNX target architecture: {arch}"),
    };
    build.compiler("qcc");
    build.flag(format!("-V{variant}"));
}

pub fn configure_builder(builder: bindgen::Builder) -> bindgen::Builder {
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let mut target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap();

    // The QNX 7.1 targets ('aarch64-unknown-nto-qnx710', 'x86_64-pc-nto-qnx710')
    // are 'target_os = "nto"' and carry the version in 'target_env' ("nto71"),
    // as did the older QNX 8.0 'nto-qnx800' targets ("nto80"). Current Rust names
    // the QNX 8.0 targets 'target_os = "qnx"' ('aarch64-unknown-qnx',
    // 'x86_64-pc-qnx') with an empty 'target_env'.
    if target_os == "qnx" && target_env.is_empty() {
        target_env = String::from("qnx80");
    }

    let mut builder = builder;

    // NOTE: needs to live as long as compiler_args
    let target_triple_flag: String;

    // Common compiler defines for QNX
    let mut compiler_args = vec![
        "-D__QNXNTO__",
        "-D__NO_INLINE__",
        "-D__DEPRECATED",
        "-D__unix__",
        "-D__unix",
        "-D__ELF__",
        "-D__LITTLEENDIAN__",
    ];

    // Version-specific compiler defines for QNX
    match target_env.as_str() {
        "nto71" => {
            compiler_args.push("-D__QNX__");
            compiler_args.push("-D__GNUC__=8");
            compiler_args.push("-D__GNUC_MINOR__=3");
            compiler_args.push("-D__GNUC_PATCHLEVEL__=0");
        }
        "nto80" | "qnx80" => {
            let target_triple = if target_env == "qnx80" {
                format!("{target_arch}-unknown-nto-800")
            } else {
                std::env::var("TARGET").unwrap().replace("qnx800", "800")
            };
            target_triple_flag = format!("--target={}", target_triple);
            compiler_args.push(&target_triple_flag);
            compiler_args.push("-D__QNX__=800");
            compiler_args.push("-D__GNUC__=12");
            compiler_args.push("-D__GNUC_MINOR__=2");
            compiler_args.push("-D__GNUC_PATCHLEVEL__=0");
        }
        _ => {
            panic!(
                "Unsupported QNX target environment: {target_env}. Only nto71, nto80 and qnx80 are supported.",
            );
        }
    }

    // Architecture-specific compiler defines for QNX
    if target_arch == "x86_64" {
        compiler_args.push("-D__X86_64__");
    }

    for arg in &compiler_args {
        builder = builder.clang_arg(*arg);
    }

    if let Ok(sysroot) = env::var("QNX_TARGET") {
        builder = builder.clang_arg(format!("--sysroot={sysroot}"));
        builder = builder.clang_arg(format!("-I{sysroot}/usr/include"));
        builder = builder.clang_arg(format!("-I{sysroot}/usr/include/c++/v1"));
    } else {
        panic!("QNX_TARGET environment variable not set for QNX build")
    }

    builder
}
