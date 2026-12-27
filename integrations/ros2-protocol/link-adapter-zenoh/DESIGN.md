# Design Notes

Notable limits of the `rmw_zenoh_cpp` adapter for the `iceoryx2-link`.

* `rmw_zenoh_cpp` on Humble writes `TypeHashNotSupported` where Jazzy and
  newer write the type hash into key expressions and liveliness tokens, so
  a Humble node talks only to Humble nodes.
* One gateway bridges either Humble or Jazzy and newer nodes on a domain,
  since it declares its endpoints with one type hash per type.
* An `iceoryx2` server reaches ROS 2 only once a ROS 2 endpoint of its type
  exists, since the gateway learns the type hash from that endpoint.
* A bridged service declares both a server and a client token, since the
  gateway serves ROS 2 clients and calls ROS 2 servers on the same service.
