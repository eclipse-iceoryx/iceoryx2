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

import os
import stat
import sys
from pathlib import Path

import iceoryx2 as iox2
import pytest


def _static_config_path(config: iox2.config.Config) -> Path:
    # The bindings expose the resource root and prefix, but not the storage layout.
    directory = Path(config.global_cfg.root_path.to_string()) / "services"
    prefix = config.global_cfg.prefix.to_string()
    files = list(directory.glob(f"{prefix}*.service"))
    assert len(files) == 1
    return files[0]


def test_list_reports_corrupt_service_details() -> None:
    config = iox2.testing.generate_isolated_config()
    node = iox2.NodeBuilder.new().config(config).create(iox2.ServiceType.Ipc)
    service_name = iox2.testing.generate_service_name()
    service = node.service_builder(service_name).event().create()

    services = iox2.Service.list(config, iox2.ServiceType.Ipc)
    assert len(services) == 1
    assert services[0].name() == service_name

    static_file = _static_config_path(config)
    original = static_file.read_bytes()
    original_mode = stat.S_IMODE(static_file.stat().st_mode)
    try:
        static_file.chmod(original_mode | stat.S_IWUSR)
        static_file.write_bytes(b"\0" * len(original))
        static_file.chmod(original_mode)
        with pytest.raises(iox2.ServiceDetailsError) as details_error:
            iox2.Service.details(
                service_name, config, iox2.MessagingPattern.Event, iox2.ServiceType.Ipc
            )
        assert "FailedToDeserializeStaticServiceInfo" in str(details_error.value)

        with pytest.raises(iox2.ServiceDetailsError) as list_error:
            iox2.Service.list(config, iox2.ServiceType.Ipc)
        assert "FailedToDeserializeStaticServiceInfo" in str(list_error.value)
    finally:
        static_file.chmod(original_mode | stat.S_IWUSR)
        static_file.write_bytes(original)
        static_file.chmod(original_mode)

    assert len(iox2.Service.list(config, iox2.ServiceType.Ipc)) == 1
    del service
    del node


def test_list_distinguishes_enumeration_and_detail_permission_errors(
    tmp_path: Path,
) -> None:
    if sys.platform == "win32":
        pytest.skip("requires POSIX permissions")
    elif os.geteuid() == 0:
        pytest.skip("requires an unprivileged user")

    config = iox2.testing.generate_isolated_config()
    config.global_cfg.root_path = iox2.Path.new(str(tmp_path))
    node = iox2.NodeBuilder.new().config(config).create(iox2.ServiceType.Ipc)
    service = (
        node.service_builder(iox2.testing.generate_service_name()).event().create()
    )
    static_file = _static_config_path(config)
    file_mode = stat.S_IMODE(static_file.stat().st_mode)
    service_dir = static_file.parent
    directory_mode = stat.S_IMODE(service_dir.stat().st_mode)
    try:
        # Read-only group permission keeps the file initialized but unreadable by
        # its owner. Owner read/write mode would instead mark initialization in progress.
        static_file.chmod(stat.S_IRGRP)
        with pytest.raises(iox2.ServiceDetailsError, match="InsufficientPermissions"):
            iox2.Service.list(config, iox2.ServiceType.Ipc)
        static_file.chmod(file_mode)

        service_dir.chmod(0)
        with pytest.raises(iox2.ServiceListError, match="InsufficientPermissions"):
            iox2.Service.list(config, iox2.ServiceType.Ipc)
    finally:
        service_dir.chmod(directory_mode)
        static_file.chmod(file_mode)

    assert len(iox2.Service.list(config, iox2.ServiceType.Ipc)) == 1
    del service
    del node
