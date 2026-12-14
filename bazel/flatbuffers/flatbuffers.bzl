# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache Software License 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
# which is available at https://opensource.org/licenses/MIT.
#
# SPDX-License-Identifier: Apache-2.0 OR MIT

load("@rules_cc//cc:defs.bzl", "cc_library")

package(default_visibility = ["//visibility:public"])

config_setting(
    name = "platform_freebsd",
    constraint_values = ["@platforms//os:freebsd"],
)

config_setting(
    name = "platform_openbsd",
    constraint_values = ["@platforms//os:openbsd"],
)

filegroup(
    name = "public_headers",
    srcs = glob(
        ["include/flatbuffers/*.h"],
    ),
)

cc_library(
    name = "flatbuffers",
    hdrs = [":public_headers"],
    strip_include_prefix = "/include",
    deps = ["//src:flatbuffers"],
)
