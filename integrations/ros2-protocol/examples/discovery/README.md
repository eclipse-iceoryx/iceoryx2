# Discovery

This example lists the `iceoryx2` services whose names start with `ros2://`,
with their messaging pattern and payload types. The gateway creates such a
service for every ROS 2 topic and service it bridges, so the list shows the
ROS 2 graph as `iceoryx2` sees it, even when no `iceoryx2` application uses
these services yet.

## How to Run

Set up the terminals as described in the [examples README](../README.md).

### Terminal 1: router

```sh
ros2 run rmw_zenoh_cpp rmw_zenohd
```

### Terminal 2: gateway

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --bin iox2-link-gateway-rmw_zenoh
```

### Terminal 3: ROS 2 publisher

```sh
ros2 run demo_nodes_cpp talker
```

### Terminal 4: ROS 2 server

```sh
ros2 run demo_nodes_cpp add_two_ints_server
```

### Terminal 5: discovery

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --example discovery
```

The example prints the topic and the service of the ROS 2 nodes:

```text
ros2://services/add_two_ints
  messaging pattern: RequestResponse
  request type: example_interfaces/srv/AddTwoInts_Request
  response type: example_interfaces/srv/AddTwoInts_Response
ros2://topics/chatter
  messaging pattern: PublishSubscribe
  payload type: example_interfaces/msg/String
```

In the other direction, the gateway is a node of the ROS 2 graph:

```sh
ros2 node list
```

```text
/add_two_ints_server
/iceoryx2_link_gateway
/talker
```

It has a publisher and a subscriber for every topic and a server and a client
for every service it bridges:

```sh
ros2 node info /iceoryx2_link_gateway
```

```text
/iceoryx2_link_gateway
  Subscribers:
    /chatter: example_interfaces/msg/String
  Publishers:
    /chatter: example_interfaces/msg/String
  Service Servers:
    /add_two_ints: example_interfaces/srv/AddTwoInts
  Service Clients:
    /add_two_ints: example_interfaces/srv/AddTwoInts
  Action Servers:

  Action Clients:
```
