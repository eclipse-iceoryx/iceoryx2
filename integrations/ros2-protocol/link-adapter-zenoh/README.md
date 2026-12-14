# iceoryx2-integrations-ros2-protocol-link-adapter-zenoh

> [!IMPORTANT]
> The link is currently a prototype and requires validation in real
> deployments. Only recommended for experimentation in development
> deployments.
>
> If encountering issues, create an issue to help us converge to stability.

A link adapter for ROS 2 systems on `rmw_zenoh_cpp`, the zenoh based ROS 2
middleware available from Humble on. The adapter speaks the protocol of
`rmw_zenoh_cpp` over a zenoh session, so a gateway places `iceoryx2` services
into a ROS 2 graph without `rcl` and without a ROS 2 installation.

The service `ros2://topics/<name>` maps to the ROS 2 topic `/<name>` and
`ros2://services/<name>` to the ROS 2 service `/<name>`. The payload is a
byte slice holding the CDR of the message, and its type name is the ROS 2
type, for example `std_msgs/msg/String`.

[DESIGN.md](DESIGN.md) lists the limits of the design.

## Usage

The [gateway CLI](../link-gateway-cli-zenoh/README.md) runs the adapter. The
[examples](../examples/README.md) show `iceoryx2` applications that talk to
ROS 2 nodes through it.
