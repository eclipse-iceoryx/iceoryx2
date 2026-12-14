# Request-Response

This example shows an `iceoryx2` client and server that call and serve the
ROS 2 service `/add_two_ints` of type `example_interfaces/srv/AddTwoInts`. The
gateway maps the `iceoryx2` service `ros2://services/add_two_ints` to this
service.

The request and the response payloads are byte slices holding the request and
the response in the CDR encoding of ROS 2. Their type names are the ROS 2 types
`example_interfaces/srv/AddTwoInts_Request` and
`example_interfaces/srv/AddTwoInts_Response`. The examples encode and decode
the CDR by hand in [mod.rs](mod.rs).

The client sends a request every second and prints the sum in the response.
The server answers every request with the sum.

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

#### Terminal 3: ROS 2 server

```sh
ros2 run demo_nodes_cpp add_two_ints_server
```

#### Terminal 4: iceoryx2 client

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --example request_response_client
```

Terminal 4 prints the requests and the sums from the ROS 2 server:

```text
send request: 1 + 1 ...
  received response: 2
send request: 2 + 2 ...
  received response: 4
send request: 3 + 3 ...
  received response: 6
```

### From ROS 2 to iceoryx2

Keep the router and the gateway running and stop the other terminals.

#### Terminal 3: iceoryx2 server

```sh
cargo run --manifest-path integrations/ros2-protocol/Cargo.toml --example request_response_server
```

#### Terminal 4: ROS 2 client

```sh
ros2 service call /add_two_ints example_interfaces/srv/AddTwoInts "{a: 2, b: 3}"
```

Terminal 4 prints the response of the server:

```text
waiting for service to become available...
requester: making request: example_interfaces.srv.AddTwoInts_Request(a=2, b=3)

response:
example_interfaces.srv.AddTwoInts_Response(sum=5)
```
