# iox2-link-gateway-ros2

> [!IMPORTANT]
> The ROS 2 integrations are currently prototypes and require validation in
> real ROS 2 workflows. Only recommended for experimentation in development
> deployments.
>
> If encountering issues, create an issue to help us converge to stability.

CLI running the link's gateway between iceoryx2 services and ROS 2 topics.

## Coupling to ROS 2 workspaces

The crate links `rcl` at build time and loads message typesupport
libraries at runtime, so a **sourced ROS 2 environment is required both to
build and to run it**. A build is tied to the distribution it was built
against. Rebuild if switching distributions.

## Usage

From the repository, in a sourced shell (e.g. the development distrobox,
see [../README.md](../README.md)):

```bash
cargo run --bin iox2-link-gateway-ros2 -- --help
```

## Overlays

By default, the Flatbuffer translator expects are schema that matches the
layout of the corresponding ROS 2 message. An overlay can be defined to
describe differences that the translator should accomodate:

```toml
[[overlay]]
ros2 = "rcl_interfaces/msg/Log"
flatbuffer = "example.Log"
pairs = [
    # A field of another name.
    { ros2 = "msg", flatbuffer = "message" },
    # A field of another integer or float type.
    { ros2 = "line", flatbuffer = "line", lossy = true },
    # A member that holds the value of its field times a factor.
    { ros2 = "level", flatbuffer = "level", factor = 10 },
    # Members of a nested message held by fields of the table.
    { ros2 = "stamp.sec", flatbuffer = "sec" },
    { ros2 = "stamp.nanosec", flatbuffer = "nsec" },
]
constants = [
    # A member without a field.
    { ros2 = "function", value = "" },
    # A field without a member.
    { flatbuffer = "version", value = 1 },
]
```

```bash
cargo run --bin iox2-link-gateway-ros2 -- --translator Flatbuffer --overlays overlays.toml
```
