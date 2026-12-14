# ROS 2 Protocol Examples

> [!IMPORTANT]
> The link is currently a prototype and requires validation in real
> deployments. Only recommended for experimentation in development
> deployments.
>
> If encountering issues, create an issue to help us converge to stability.

`iceoryx2` applications that talk to ROS 2 nodes on `rmw_zenoh_cpp` through
the [gateway CLI](../link-gateway-cli-zenoh/README.md). The `iceoryx2` side,
the gateway included, needs no ROS 2 installation.

## Overview

| Name                                   | Description                                                                                 |
| -------------------------------------- | ------------------------------------------------------------------------------------------- |
| [publish-subscribe](publish_subscribe) | An `iceoryx2` publisher and subscriber exchanging `std_msgs/msg/String` with a ROS 2 topic. |
| [request-response](request_response)   | An `iceoryx2` client and server calling and serving the ROS 2 service `/add_two_ints`.      |
| [discovery](discovery)                 | Lists the ROS 2 topics and services the gateway bridges as `iceoryx2` services.             |

## Setup

The ROS 2 side needs a ROS 2 distribution with `rmw_zenoh_cpp`,
`demo_nodes_cpp` and `example_interfaces`. Run every command of the examples
from the repository root, each in its own terminal, and set up every terminal
that runs a `ros2` command with:

```sh
source /opt/ros/<distro>/setup.bash
export RMW_IMPLEMENTATION=rmw_zenoh_cpp
```
