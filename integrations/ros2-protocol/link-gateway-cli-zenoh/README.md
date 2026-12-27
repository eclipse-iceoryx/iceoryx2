# iox2-link-gateway-rmw_zenoh

> [!IMPORTANT]
> The link is currently a prototype and requires validation in real
> deployments. Only recommended for experimentation in development
> deployments.
>
> If encountering issues, create an issue to help us converge to stability.

CLI running the link's gateway between `iceoryx2` services and ROS 2 systems
on `rmw_zenoh_cpp`, with the
[`rmw_zenoh_cpp` adapter](../link-adapter-zenoh/README.md). It needs no ROS 2
installation.

## Usage

The gateway joins the ROS 2 domain of `ROS_DOMAIN_ID` through the
`rmw_zenoh_cpp` router on `tcp/localhost:7447`, with the session config of
`rmw_zenoh_cpp`. `--zenoh-config` or `ZENOH_SESSION_CONFIG_URI` name another
zenoh config file.

```bash
ros2 run rmw_zenoh_cpp rmw_zenohd
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml \
    --bin iox2-link-gateway-rmw_zenoh -- --help
```

The [examples](../examples/README.md) show `iceoryx2` applications that talk to
ROS 2 nodes through the gateway.

## End-to-End Tests

The end-to-end tests need a sourced ROS 2 distribution with
`rmw_zenoh_cpp`, `demo_nodes_cpp` and `example_interfaces`, `expect` and a
running router:

```bash
export RMW_IMPLEMENTATION=rmw_zenoh_cpp
ros2 run rmw_zenoh_cpp rmw_zenohd &
just test-e2e integrations-ros2-protocol
```
