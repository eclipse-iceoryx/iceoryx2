<!-- markdownlint-disable MD013 The new format requires longer lines -->

# iceoryx2 v?.?.?

## [v?.?.?](https://github.com/eclipse-iceoryx/iceoryx2/tree/v?.?.?)

[Full Changelog](https://github.com/eclipse-iceoryx/iceoryx2/compare/v?.?.?...v?.?.?)

### Features

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#818](https://github.com/eclipse-iceoryx/iceoryx2/issues/818) Propagate request-response services through the link gateway
* [#818](https://github.com/eclipse-iceoryx/iceoryx2/issues/818) Update the ROS 2 link adapter to support request-response
* [#1896](https://github.com/eclipse-iceoryx/iceoryx2/issues/1896) Add hand-written flatbuffer translation example for the ROS 2 gateway
* [#1896](https://github.com/eclipse-iceoryx/iceoryx2/issues/1896) Add a reflection-based flatbuffer translator to the ROS 2 gateway
* [#2011](https://github.com/eclipse-iceoryx/iceoryx2/issues/2011) Add a publish-subscribe latency benchmark with a FlatBuffers payload
* [#2031](https://github.com/eclipse-iceoryx/iceoryx2/issues/2031) Notify the event service named after a service when the link delivered samples to it
* [#2078](https://github.com/eclipse-iceoryx/iceoryx2/issues/2078) Allocate the sample reference counters of a grown data segment only when the data segment grows
* [#2082](https://github.com/eclipse-iceoryx/iceoryx2/issues/2082) Keep the contents of a static storage in memory and close its file
* [#2084](https://github.com/eclipse-iceoryx/iceoryx2/issues/2084) Stop iterating a slot map after its last element
* [#2094](https://github.com/eclipse-iceoryx/iceoryx2/issues/2094) Add a process-local trigger concept to `iceoryx2-cal` with an implementation based on a socket pair
* [#2094](https://github.com/eclipse-iceoryx/iceoryx2/issues/2094) Add the `UserTrigger`, created by a `Node`, that wakes up a `WaitSet` from any thread of the process
* [#2094](https://github.com/eclipse-iceoryx/iceoryx2/issues/2094) Add the user trigger to the C and C++ bindings
* [#2094](https://github.com/eclipse-iceoryx/iceoryx2/issues/2094) Add the user trigger to the Python binding
* [#2094](https://github.com/eclipse-iceoryx/iceoryx2/issues/2094) Add the user trigger examples in Rust, C, C++ and Python
* [#2098](https://github.com/eclipse-iceoryx/iceoryx2/issues/2098) Close the file descriptor of a dynamic storage once its shared memory is mapped
* [#2100](https://github.com/eclipse-iceoryx/iceoryx2/issues/2100) Add clock cocnept to abstract the source of time for every time-dependent iceoryx2 operation
* [#2114](https://github.com/eclipse-iceoryx/iceoryx2/issues/2114) Truncate a loaned slice sample so that only its first elements are sent
* [#2122](https://github.com/eclipse-iceoryx/iceoryx2/issues/2122) Truncate a loaned slice request or response so that only its first elements are sent
* [#2149](https://github.com/eclipse-iceoryx/iceoryx2/issues/2149) Optimize memory chunk reference counting
* [#2179](https://github.com/eclipse-iceoryx/iceoryx2/issues/2179) Add `chmod` and `chown` to POSIX abstraction
* [#2184](https://github.com/eclipse-iceoryx/iceoryx2/issues/2184) Add option to override the service types for the language bindings with a custom implementation
* [#2191](https://github.com/eclipse-iceoryx/iceoryx2/issues/2191) Optimize sending samples and reclaiming the samples of a disconnected receiver
* [#2209](https://github.com/eclipse-iceoryx/iceoryx2/issues/2209) Record flatbuffer root type in the type name of flatbuffer payloads
* [#2226](https://github.com/eclipse-iceoryx/iceoryx2/issues/2226) Add overlays to the flatbuffer translator of the ROS 2 gateway to translate between messages and tables of different structure
* [#2271](https://github.com/eclipse-iceoryx/iceoryx2/issues/2271) Implement `AtomicCopy` for `RelocatableOption`
* [#2272](https://github.com/eclipse-iceoryx/iceoryx2/issues/2272) Add a link adapter and gateway for ROS 2 systems on rmw_zenoh
* [#2272](https://github.com/eclipse-iceoryx/iceoryx2/issues/2272) Add the publish-subscribe, request-response and discovery examples for the rmw_zenoh gateway
* [#2276](https://github.com/eclipse-iceoryx/iceoryx2/issues/2276) Match flatbuffer services opened with different versions of the same schema

### Bugfixes

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#60](https://github.com/eclipse-iceoryx/iceoryx2/issues/60) Mark `BumpAllocator::new` as unsafe and improve `OwningPointer` checks
* [#320](https://github.com/eclipse-iceoryx/iceoryx2/issues/320) Fix sending FDs with unix domain sockets
* [#816](https://github.com/eclipse-iceoryx/iceoryx2/issues/816) Show the iceoryx2 version in `iox2`, `iox2 node`, `iox2 service` and `iox2 link` also when they are built with Bazel
* [#1181](https://github.com/eclipse-iceoryx/iceoryx2/issues/1181) Fix large shared memory demand for 32-bit Windows applications
* [#1515](https://github.com/eclipse-iceoryx/iceoryx2/issues/1515) Update dependencies in zenoh: rustls-webpki from 0.103.13 to 0.103.16, webpki-roots and webpki-roots-certs from 1.0.7 to 1.0.10
* [#1737](https://github.com/eclipse-iceoryx/iceoryx2/issues/1737) Stop printing a Win32 API error when listing shared memory on Windows reaches the last entry
* [#2018](https://github.com/eclipse-iceoryx/iceoryx2/issues/2018) Return `InvalidListenerKey` instead of panicking when notifying with a listener key whose index exceeds the service capacity
* [#2028](https://github.com/eclipse-iceoryx/iceoryx2/issues/2028) Support services with a custom payload alignment in the link
* [#2035](https://github.com/eclipse-iceoryx/iceoryx2/issues/2035) Loan samples, requests and responses without a heap allocation
* [#2044](https://github.com/eclipse-iceoryx/iceoryx2/issues/2044) Respect the order of `PATH` when looking up CLI commands
* [#2045](https://github.com/eclipse-iceoryx/iceoryx2/issues/2045) List a CLI command only once when it is found in multiple search paths
* [#2050](https://github.com/eclipse-iceoryx/iceoryx2/issues/2050) Find CLI commands in the folder of the running binary and prefer them over the ones in `PATH`
* [#2062](https://github.com/eclipse-iceoryx/iceoryx2/issues/2062) Grant DELETE rights to the file owner in the Windows DACL
* [#2090](https://github.com/eclipse-iceoryx/iceoryx2/issues/2090) Return the system-in-flux error from the C open-or-create functions instead of recursing
* [#2094](https://github.com/eclipse-iceoryx/iceoryx2/issues/2094) Fail a send to a socket pair on Windows when its peer is gone, like on POSIX
* [#2124](https://github.com/eclipse-iceoryx/iceoryx2/issues/2124) Remove clone impl from RelocatablePointer
* [#2137](https://github.com/eclipse-iceoryx/iceoryx2/issues/2137) Fix typo in `BackpressureAction` enum
* [#2142](https://github.com/eclipse-iceoryx/iceoryx2/issues/2142) Initialize the node counter of the global management segment when the segment is created
* [#2144](https://github.com/eclipse-iceoryx/iceoryx2/issues/2144) Remove the service tag after the service resources, so that a process killed while removing a service no longer leaves the service unusable
* [#2177](https://github.com/eclipse-iceoryx/iceoryx2/issues/2177) Free the handle table entry of a closed unix datagram socket on Windows
* [#2195](https://github.com/eclipse-iceoryx/iceoryx2/issues/2195) Keep thread names terminated on macOS and reject names that do not fit
* [#2215](https://github.com/eclipse-iceoryx/iceoryx2/issues/2215) Add missing `slice_len` function in `PendingResponse`
* [#2219](https://github.com/eclipse-iceoryx/iceoryx2/issues/2219) Return `LoanError` instead of crashing when a C++ loan with a user header fails
* [#2222](https://github.com/eclipse-iceoryx/iceoryx2/issues/2222) Free the builder struct in `iox2_waitset_builder_create`, which leaked 48 bytes for every `WaitSet` created from C or C++
* [#2223](https://github.com/eclipse-iceoryx/iceoryx2/issues/2223) Free the node, WaitSet and service builders that are dropped without being consumed
* [#2223](https://github.com/eclipse-iceoryx/iceoryx2/issues/2223) Free the port builders that are dropped without being consumed
* [#2224](https://github.com/eclipse-iceoryx/iceoryx2/issues/2224) Panic safe drop in `Vec`
* [#2232](https://github.com/eclipse-iceoryx/iceoryx2/issues/2232) Apply the sanitizer flags when building with `-DSANITIZERS=ON`
* [#2237](https://github.com/eclipse-iceoryx/iceoryx2/issues/2237) Wait for another process to set the final permissions of the iceoryx2 folders with dev permissions instead of failing
* [#2255](https://github.com/eclipse-iceoryx/iceoryx2/issues/2255) Make timed semaphore waits on Windows wait until the deadline
* [#2256](https://github.com/eclipse-iceoryx/iceoryx2/issues/2256) Release the attribute set of every listed service in the C examples and document that the receiver owns it
* [#2257](https://github.com/eclipse-iceoryx/iceoryx2/issues/2257) Pass the sanitizer flags on to programs that link the static C++ library
* [#2258](https://github.com/eclipse-iceoryx/iceoryx2/issues/2258) End the requests the ROS 2 gateway sent once no ROS 2 server serves the service
* [#2264](https://github.com/eclipse-iceoryx/iceoryx2/issues/2264) Pass the coverage flags on to programs that link the C++ libraries
* [#2265](https://github.com/eclipse-iceoryx/iceoryx2/issues/2265) Fix the example README commands that fail, the drop order of the C++ event multiplexing waiter and the leaks of the C blackboard examples
* [#2268](https://github.com/eclipse-iceoryx/iceoryx2/issues/2268) Make clippy and rustdoc pass for every crate checked on its own
* [#2275](https://github.com/eclipse-iceoryx/iceoryx2/issues/2275) Fix data race in `UniqueIndexSet`
* [#2280](https://github.com/eclipse-iceoryx/iceoryx2/issues/2280) Store the used chunk lists of a connection as bits, which makes them 8 times smaller
* [#2285](https://github.com/eclipse-iceoryx/iceoryx2/issues/2285) Give the loan slot of an active request back when a response loan fails
* [#2288](https://github.com/eclipse-iceoryx/iceoryx2/issues/2288) Fix data race in `SafelyOverflowingIndexQueue`
* [#2302](https://github.com/eclipse-iceoryx/iceoryx2/issues/2302) Remove a service only once when several processes close it at the same time
* [#2321](https://github.com/eclipse-iceoryx/iceoryx2/issues/2321) Release Windows permission-conversion security descriptors and SDDL buffers after use; retain owner SID strings until copying completes
* [#2341](https://github.com/eclipse-iceoryx/iceoryx2/issues/2341) Fix deadlock when trying to open a dynamic storage of size == 0
* [#2347](https://github.com/eclipse-iceoryx/iceoryx2/issues/2347) Keep the requests of remote clients in the link adapter while the link client is at its active request limit instead of losing them
* [#2349](https://github.com/eclipse-iceoryx/iceoryx2/issues/2349) Resolve a service the link refused again whenever the opposing side changes, so it is bridged once the backend can resolve it
* [#2354](https://github.com/eclipse-iceoryx/iceoryx2/issues/2354) Return `InvalidKey` or `InvalidValue` instead of crashing when an empty attribute key or value is defined or required from C or C++
* [#2355](https://github.com/eclipse-iceoryx/iceoryx2/issues/2355) Read attribute keys and values of full length completely in the C++ bindings instead of cutting off the last character or reading past the buffer
* [#2370](https://github.com/eclipse-iceoryx/iceoryx2/issues/2370) Fix FreeBSD build on aarch64
* [#2387](https://github.com/eclipse-iceoryx/iceoryx2/issues/2387) Keep a sample, request or response alive in Python while a memory view or a structure element of its payload exists
* [#2387](https://github.com/eclipse-iceoryx/iceoryx2/issues/2387) Make the slices and memory views of received samples, requests and responses read-only in Python

### Refactoring

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#818](https://github.com/eclipse-iceoryx/iceoryx2/issues/818) Factor the sample transcoding out of the gateway's publish-subscribe relay
* [#935](https://github.com/eclipse-iceoryx/iceoryx2/issues/935) Include type stubs in Python bindings package
* [#1896](https://github.com/eclipse-iceoryx/iceoryx2/issues/1896) Find a flatbuffer schema file nested in directories matching its namespace
* [#1977](https://github.com/eclipse-iceoryx/iceoryx2/issues/1977) Restructure the ROS 2 gateway into a link gateway with a ROS 2 adapter
* [#1977](https://github.com/eclipse-iceoryx/iceoryx2/issues/1977) Remove the former gateway core in `iceoryx2-gateway/`, superseded by the link crates
* [#1977](https://github.com/eclipse-iceoryx/iceoryx2/issues/1977) Tidy up implementation of the link's discovery state
* [#2010](https://github.com/eclipse-iceoryx/iceoryx2/issues/2010) Receive bytes from a tunnel directly into loaned samples
* [#2211](https://github.com/eclipse-iceoryx/iceoryx2/issues/2211) Split flatbuffers-generated into two crates, one for production and one for tests and examples
* [#2315](https://github.com/eclipse-iceoryx/iceoryx2/issues/2315) Drain history when publisher is dropped
* [#2327](https://github.com/eclipse-iceoryx/iceoryx2/issues/2327) Run language binding tests only for built-in service types
* [#2334](https://github.com/eclipse-iceoryx/iceoryx2/issues/2334) Avoid the hardware divide in `math::align` for power-of-two alignments
* [#2357](https://github.com/eclipse-iceoryx/iceoryx2/issues/2357) Create iceoryx2 resources in subfolders of the iceoryx2 root folder if the concept implementation supports it

### Workflow

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#1178](https://github.com/eclipse-iceoryx/iceoryx2/issues/1178) Use loom atomics and cells in `iceoryx2-bb-concurrency` with `--cfg loom` and add loom tests for the SPSC index queue
* [#1178](https://github.com/eclipse-iceoryx/iceoryx2/issues/1178) Add Loom tests for the SPSC safely overflowing index queue
* [#1178](https://github.com/eclipse-iceoryx/iceoryx2/issues/1178) Add Loom tests for the MPMC unique index set
* [#2057](https://github.com/eclipse-iceoryx/iceoryx2/issues/2057) Migrate Bazel Rust builds to rules_rs; support Bazel 7.5.0 or newer with compatibility patches
* [#2063](https://github.com/eclipse-iceoryx/iceoryx2/issues/2063) Add testing function to remove all resources under a specific config
* [#2068](https://github.com/eclipse-iceoryx/iceoryx2/issues/2068) Add `just` script to orechestrate execution of end-to-end tests
* [#2131](https://github.com/eclipse-iceoryx/iceoryx2/issues/2131) Forward interrupt errors to end-user API
* [#2181](https://github.com/eclipse-iceoryx/iceoryx2/issues/2181) Consolidate flatc generated bindings and schemas in one crate and verify them in CI against the pinned flatbuffers version
* [#2201](https://github.com/eclipse-iceoryx/iceoryx2/issues/2201) Publish Linux aarch64 and free-threaded stable ABI (`abi3t`, CPython 3.15+) Python wheels
* [#2317](https://github.com/eclipse-iceoryx/iceoryx2/issues/2317) Run Kani proofs for `math::align` in CI and with `just verify sdk kani`
* [#2188](https://github.com/eclipse-iceoryx/iceoryx2/issues/2188) Set default supported Bazel version to 8 (see [API Breaking Changes](#api-breaking-changes) regarding Bazel 7 support)
* [#2317](https://github.com/eclipse-iceoryx/iceoryx2/issues/2317) Add Kani proofs for the bump allocator and fix overflow when aligning an allocation address
* [#2317](https://github.com/eclipse-iceoryx/iceoryx2/issues/2317) Add Kani proofs for `PointerOffset` and document the largest offset it can store

### New API features

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#2046](https://github.com/eclipse-iceoryx/iceoryx2/issues/2046) Add abstraction for named pipes to `iceoryx2-bb-posix` and concept for event-triggering
* [#2076](https://github.com/eclipse-iceoryx/iceoryx2/issues/2076) Expose the names of ports in the port details of the C and C++ bindings
* [#2108](https://github.com/eclipse-iceoryx/iceoryx2/issues/2108) Extend Python bindings with an API to serialize the iceoryx2 config to toml
* [#2330](https://github.com/eclipse-iceoryx/iceoryx2/issues/2330) Access iceoryx2 version of a node

### API Breaking Changes

1. The gateway has been restructured to fit the link architecture, in which
   the link extends `iceoryx2` services across the boundary of a shared memory
   domain through an abstracted backend.

   The gateway is now one of the possible backends, in addition to the tunnel.
   Integration with the gateway is done via the adapter trait which specifies
   the minimal functionality an implementation must provide. The trait is now
   implemented for ROS 2.

   The crates containing the ROS 2 implementation have been renamed accordingly
   within `integrations/ros2`.

   | old                                          | new / equivalent                                 |
   | -------------------------------------------- | ------------------------------------------------ |
   | `iceoryx2-gateway`                           | `iceoryx2-link`, `iceoryx2-link-gateway`         |
   | `iceoryx2-gateway-backend`                   | `iceoryx2-link-backend`, `iceoryx2-link-adapter` |
   | `iceoryx2-gateway-conformance-tests`         | `iceoryx2-link-conformance-tests`                |
   | `iceoryx2-gateway-testing`                   | `iceoryx2-link-testing`                          |
   | `iceoryx2-integrations-ros2-gateway-backend` | `iceoryx2-integrations-ros2-link-adapter`        |
   | `iceoryx2-integrations-ros2-gateway-cli`     | `iceoryx2-integrations-ros2-link-gateway-cli`    |

   The API to create a gateway has been changed to fit the new architecture.
   A gateway is now instantiated with an adapter implementation, a mapping and
   a translator. The instantiated gateway is then passed to a link to connect
   it to services visible to a provided node. The link tracks local services
   itself.

    ```rust
    // old
    use iceoryx2_gateway::Gateway;
    use iceoryx2_integrations_ros2_gateway_backend::{PlainStructTranslator, PrefixMapping, Ros2Backend};

    let gateway_config = iceoryx2_gateway::Config::default();
    let iceoryx_config = iceoryx2::config::Config::default();
    let backend_config = iceoryx2_integrations_ros2_gateway_backend::Config::default();

    let mut gateway = Gateway::<ipc::Service, Ros2Backend<ipc::Service, PrefixMapping, PlainStructTranslator>>::new()
        .gateway_config(gateway_config)
        .iceoryx_config(iceoryx_config)
        .backend_config(backend_config)
        .mapping(PrefixMapping::new(allowlist))
        .polled()
        .create()?;

    gateway.discover()?;
    gateway.propagate()?;
    let services = gateway.bridged_services();

    // new
    use iceoryx2_integrations_ros2_link_adapter::{
        Config as AdapterConfig, PlainStructTranslator, PrefixMapping, Ros2Adapter,
    };
    use iceoryx2_link::Link;
    use iceoryx2_link_gateway::Gateway;

    let config = iceoryx2::config::Config::default();
    let node = NodeBuilder::new().config(&config).create::<ipc::Service>()?;
    let adapter = Ros2Adapter::new(&AdapterConfig::default())?;

    let mut link = Link::new(
        node,
        Gateway::new(adapter, PrefixMapping::new(allowlist), PlainStructTranslator),
    );

    link.discover()?;
    link.propagate()?;
    let bridges = link.bridges();
    ```

2. The `WaitSetBuilder` can no longer be directly instantiated. First a `Node`
   must be created and this can return a `WaitSetBuilder`

    ```rust
    // old
    let waitset = WaitSetBuilder::new().create::<ipc::Service>()>?;

    // new
    let node = NodeBuilder::new().create::<ipc::Service>()?;
    let waitset = node.waitset_builder().create()?;
    ```

3. The `BackpressureAction` enum had a typo in `FollowBackpressureyStrategy`

    ```rust
    // old
    let bp_action = BackpressureAction::FollowBackpressureyStrategy;

    // new
    let bp_action = BackpressureAction::FollowBackpressureStrategy;
    ```

4. A flatbuffer service records the root type of its schema in its payload
   type name.

   The schema is read when the service is created or opened.
   The builder fails with `InvalidTypeDefinition` when the schema is not a
   binary flatbuffer schema, and with the new `TypeDefinitionHasNoRootType`
   when it is one but declares no `root_type`.

    ```text
    // old
    iox2::Flatbuffer

    // new
    iox2::Flatbuffer<Testing.UnboundedData>
    ```

5. The `Service` trait has the new associated type `LocalTrigger`, the
   process-local mechanism that wakes up a thread waiting on a `WaitSet` of
   the service variant. A custom service variant has to define it.

    ```rust
    impl iceoryx2::service::Service for CustomServiceVariant {
        // ...
        type LocalTrigger = iceoryx2_cal::trigger::recommended::Recommended;
    }
    ```

6. The default supported Bazel version is set to 8.9.0 in `.bazelversion` file and the CI is testing against it.
   The modifications for Bazel 7 remain in the Bazel files and `bazel_compatibility` for the module is still set to `>=7.5.0`
   so that users can migrate to the next version.

7. Some of the config parameter are replaced to constants or made private API.
   This are all the config options to set the `suffix` of the created resources but
   also the options to set the node and service directory. These are implementation
   details and do not need to be changed.

   ```rust
   let config = Config::default();
   // list of removed options:
   config.global.node_dir();
   config.global.service_dir();
   config.node.directoy;
   config.node.monitor_suffix;
   config.node.static_config_suffix;
   config.node.service_tag_suffix;
   config.node.port_tag_suffix;
   config.node.global_mgmt_suffix;
   config.service.directory;
   config.service.data_segment_suffix;
   config.service.static_config_storage_suffix;
   config.service.dynamic_config_storage_suffix;
   config.service.connection_suffix;
   config.service.event_connection_suffix;
   config.service.blackboard_mgmt_suffix;
   config.service.blackboard_data_suffix;
   config.service.type_definition_suffix;
   ```

8. `OwningPointer::new_with_alloc` now returns a Result indicates an Error when the size is too large

    ```rust
    // old
    let mut data_ptr = OwningPointer::<u64>::new_with_alloc(123);

    // new
    let Ok(mut data_ptr) = OwningPointer::<u64>::new_with_alloc(123)
    else {
        // Error Handling
    };
    ```

9. `BumpAllocator::new` is now marked with `unsafe` keyword

    ```rust
    // old
    let memory = [0u8; 8192];
    let allocator = BumpAllocator::new(NonNull::<u8>::from_ref(&memory[0]), memory.len());

    // new
    let memory = [0u8; 8192];
    let allocator = unsafe { BumpAllocator::new(NonNull::<u8>::from_ref(&memory[0]), memory.len()) };
    ```

<!-- markdownlint-enable MD013 -->
