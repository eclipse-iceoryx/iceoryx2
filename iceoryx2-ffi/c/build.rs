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

extern crate cbindgen;

use std::env;
use std::path::Path;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libiceoryx2_ffi_c.dylib");
    }

    // this is the out dir of the iceoryx2-ffi-c crate not the workspace out dir,
    // therefore we need to traverse to a known location and create the path for the header
    let out_dir = env::var("OUT_DIR").expect("Target output directory");
    let out_dir = Path::new(&out_dir)
        .canonicalize()
        .expect("Valid path to out_dir");
    let mut path_to_build_dir = out_dir.to_path_buf();
    let build_dir_name = Some(std::ffi::OsStr::new("build"));
    while path_to_build_dir.file_name() != build_dir_name && path_to_build_dir.pop() {}

    if path_to_build_dir.file_name() != build_dir_name {
        panic!("Could not find 'build' dir");
    }
    path_to_build_dir.pop();

    let header_path = path_to_build_dir.join("iceoryx2-ffi-c-cbindgen/include/iox2/iceoryx2.h");

    let crate_dir = env::var("CARGO_MANIFEST_DIR").expect("Cargo manifest dir");

    cbindgen::generate(crate_dir)
        .expect("Unable to generate c bindings")
        .write_to_file(header_path);
}
