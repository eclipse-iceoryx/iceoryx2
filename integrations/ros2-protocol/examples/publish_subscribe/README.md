# Publish-Subscribe

This example shows an `iceoryx2` publisher and subscriber that exchange
`std_msgs/msg/String` messages with ROS 2 nodes on the topic `/chatter`. The
gateway maps the `iceoryx2` service `ros2://topics/chatter` to this topic.

The payload is a byte slice holding the message in the CDR encoding of ROS 2,
and its type name is the ROS 2 type `std_msgs/msg/String`. The examples encode
and decode the CDR by hand in [mod.rs](mod.rs).

The publisher sends a message every second. The subscriber prints every
message it receives.

## How to Run

Set up the terminals as described in the [examples README](../README.md).

### From iceoryx2 to ROS 2

#### Terminal 1: router

```sh
ros2 run rmw_zenoh_cpp rmw_zenohd
```

#### Terminal 2: gateway

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --bin iox2-link-gateway-rmw_zenoh
```

#### Terminal 3: ROS 2 subscriber

```sh
ros2 topic echo /chatter std_msgs/msg/String
```

#### Terminal 4: iceoryx2 publisher

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --example publish_subscribe_publisher
```

Terminal 3 prints the messages of the publisher:

```text
data: 'Hello from iceoryx2: 1'
---
data: 'Hello from iceoryx2: 2'
---
data: 'Hello from iceoryx2: 3'
---
```

### From ROS 2 to iceoryx2

Keep the router and the gateway running and stop the other terminals.

#### Terminal 3: ROS 2 publisher

```sh
ros2 topic pub /chatter std_msgs/msg/String "{data: Hello from ROS 2}"
```

#### Terminal 4: iceoryx2 subscriber

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --example publish_subscribe_subscriber
```

Terminal 4 prints the messages of the ROS 2 publisher:

```text
Subscriber ready to receive data!
received: "Hello from ROS 2"
received: "Hello from ROS 2"
received: "Hello from ROS 2"
```
