# Service Protocols

## Terminology

* **Service Protocol** – A description of how participants communicate over
  `iceoryx2` services, which is selected on the service builder in place of a
  messaging pattern.
* **Protocol Builder** – A builder that is defined by a protocol and opens or
  creates all services of the protocol.
* **Elementary Port** – A port of a messaging pattern, e.g. a publisher or a
  listener.
* **Protocol Port** – A port that is provided by a protocol and built on one or
  more elementary ports.
* **Participant** – An application that communicates over a service with
  ports, whether it uses a protocol or elementary ports.
* **Built-in Protocol** – A protocol that is part of `iceoryx2`, e.g. the
  event-driven publish-subscribe protocol.
* **Third-party Protocol** – A protocol that is not part of `iceoryx2`, e.g.
  one that is defined by an application or by another project.

## Overview

A service protocol describes how participants communicate over `iceoryx2`
services. Today such conventions are agreements between applications. Every
participant has to know how a service is named, which messaging patterns are
combined and which settings are required, and has to repeat that in its own
code.

A protocol puts these conventions in one place. It is selected on the service
builder in place of a messaging pattern, and every participant that selects it
opens the same services in the same way. A protocol decides:

* the names of its services
* which services it uses, and their messaging patterns
* the ports it provides
* which settings of its services and ports it offers to the user
* the defaults of these settings, and the rules that tie them together
* the attributes that it adds to its services or requires from them
* the rules that the attributes of the user have to follow
* its own parameters

The first built-in protocol will be the event-driven publish-subscribe
protocol. It combines a publish-subscribe service with an event service of the
same name, so that every sample is sent with a notification and a subscriber
can wait for samples instead of polling for them.

## Requirements

* **R1: Protocol Selection** – A user shall be able to select a protocol when
  opening or creating a service, in place of a messaging pattern.
* **R2: Protocol-Defined Services** – All participants that select the same
  protocol with the same service name shall communicate over the same services,
  without coordinating names, messaging patterns or required settings
  themselves.
* **R3: Protocol Ports** – A protocol shall be able to provide ports that
  follow its behavior, so that a user cannot break the protocol by accident.
* **R4: Service and Port Settings** – A user of a protocol shall be able to
  configure the services and ports it is built on, unless the protocol
  restricts a setting.
* **R5: Access to the Elementary Ports** – An advanced API shall provide access
  to all elementary ports that a protocol port is built on. It is up to the
  user of that API to ensure the protocol is followed.
* **R6: Communication with Elementary Ports** – A participant that does not use
  a protocol shall be able to communicate with its participants, using
  elementary ports on the services of the protocol.
* **R7: Third-party Protocols** – It shall be possible to define a protocol
  outside of `iceoryx2`, without changing `iceoryx2`.
* **R8: Language Bindings** – A built-in protocol shall be usable from all
  languages that `iceoryx2` supports.
* **R9: No Additional Cost** – A protocol shall add no copies of the payload
  and no runtime cost beyond the elementary ports it is built on.
* **R10: Optional** – An application that does not use protocols shall not be
  affected by them.

## Use Cases

### Use-Case 1: Event-Driven Communication without Boilerplate

* **As a** developer of an application that reacts to data
* **I want** my subscribers to be woken up when a sample is sent
* **So that** I do not have to poll, and do not have to combine a
  publish-subscribe service with an event service in every participant

* **Given** a service that is opened with the event-driven publish-subscribe
  protocol
* **When** a participant sends a sample with a notifying publisher
* **Then** every listening subscriber of the service is woken up and receives
  the sample

### Use-Case 2: Definition of a Third-party Protocol

* **As a** developer with a communication need that no built-in protocol
  covers
* **I want** to define a protocol in my repository
* **So that** I do not depend on a change in `iceoryx2`, and my applications
  select my protocol on the service builder

* **Given** a third-party protocol that is defined outside of `iceoryx2`
* **When** an application selects the protocol on the service builder
* **Then** the application gets the builder of the protocol, and creates the
  services and ports that the protocol defines

### Use-Case 3: Combination of Elementary Ports in a Protocol Port

* **As a** developer of a protocol
* **I want** to build a protocol port on any number of elementary ports of any
  messaging pattern
* **So that** the protocol port offers one operation for a behavior that needs
  several services, e.g. a sample that is sent together with a notification and
  a status on a blackboard

* **Given** a protocol that defines several services with different messaging
  patterns
* **When** a participant creates a protocol port
* **Then** the protocol port contains one elementary port for each of the
  services, and uses them together

### Use-Case 4: One Convention for a Whole System

* **As a** system integrator
* **I want** to define once how the services of my system are named, which
  settings they have and which attributes they carry
* **So that** all applications of the system follow the convention without
  repeating it in their code

* **Given** a protocol that puts every service name into a namespace, and
  defines the settings and the attributes of the service
* **When** two applications select the protocol with the same service name
* **Then** both open the same service with the same settings and attributes

### Use-Case 5: Integration of Another Middleware

* **As a** developer who integrates `iceoryx2` into another middleware, e.g.
  ROS 2
* **I want** to define how the entities of that middleware map to `iceoryx2`
  services, in the repository of the integration
* **So that** the mapping is in one place, and needs no change in `iceoryx2`

* **Given** a third-party protocol that maps a topic of the middleware to
  `iceoryx2` services
* **When** the integration creates a publisher and a subscriber for a topic
* **Then** both communicate over the services of the protocol, with the
  same performance as the elementary ports

### Use-Case 6: Tools and Gateways on the Services of a Protocol

* **As a** developer of a tool or a gateway
* **I want** to communicate with the participants of a protocol that my tool
  does not know
* **So that** the tool works with every service, whether a protocol is used or
  not

* **Given** a service that is opened with a protocol
* **When** a tool opens the services of the protocol by their name and creates
  elementary ports
* **Then** the tool receives the samples and notifications of the participants
  of the protocol

### Use-Case 7: Applications in Several Languages

* **As a** team with applications in Rust, C and C++
* **I want** to use a built-in protocol from each of these languages
* **So that** the applications communicate regardless of the language they are
  written in

* **Given** a service that is opened with a built-in protocol by an application
  in Rust
* **When** an application in C++ selects the same protocol with the same
  service name
* **Then** both communicate over the same services

## Usage

### Example: Sending with a Notifying Publisher

A protocol is selected on the service builder. The port factory of the
event-driven publish-subscribe protocol creates a `NotifyingPublisher`, which
notifies on every send.

Rust:

```rust
let node = NodeBuilder::new().create::<ipc::Service>()?;

let service = node
    .service_builder(&"My/Funk/ServiceName".try_into()?)
    .protocol(EventDrivenPublishSubscribe::<u64>::new())?
    .open_or_create()?;

let notifying_publisher = service.notifying_publisher_builder().create()?;

notifying_publisher.send_copy_and_notify(1234)?;
```

C++:

```cpp
auto node = NodeBuilder().create<ServiceType::Ipc>().value();

auto service = node.service_builder(ServiceName::create("My/Funk/ServiceName").value())
                   .protocol(EventDrivenPublishSubscribe<uint64_t> {})
                   .open_or_create()
                   .value();

auto notifying_publisher = service.notifying_publisher_builder().create().value();

notifying_publisher.send_copy_and_notify(1234);
```

### Example: Receiving with a Listening Subscriber

A `ListeningSubscriber` is attached to a `WaitSet`, and wakes up when a sample
was sent.

Rust:

```rust
let listening_subscriber = service.listening_subscriber_builder().create()?;

let waitset = node.waitset_builder().create()?;
let guard = waitset.attach_notification(&listening_subscriber)?;

let on_event = |attachment_id: WaitSetAttachmentId<ipc::Service>| {
    if attachment_id.has_event_from(&guard) {
        listening_subscriber.try_wait(|_| {}).unwrap();

        while let Some(sample) = listening_subscriber.receive().unwrap() {
            println!("received: {}", *sample);
        }
    }

    CallbackProgression::Continue
};

waitset.wait_and_process(on_event)?;
```

C++:

```cpp
auto listening_subscriber = service.listening_subscriber_builder().create().value();

auto waitset = node.waitset_builder().create().value();
auto guard = waitset.attach_notification(listening_subscriber).value();

auto on_event = [&](WaitSetAttachmentId<ServiceType::Ipc> attachment_id) {
    if (attachment_id.has_event_from(guard)) {
        listening_subscriber.try_wait([](auto) { });

        auto sample = listening_subscriber.receive();
        while (sample.has_value()) {
            std::cout << "received: " << sample->payload() << std::endl;
            sample = listening_subscriber.receive();
        }
    }

    return CallbackProgression::Continue;
};

waitset.wait_and_process(on_event);
```

### Example: Configuring the Services and Ports

The protocol builder offers the settings of its two services, and the builders
of the protocol ports offer the settings of their elementary ports.

Rust:

```rust
let service = node
    .service_builder(&"My/Funk/ServiceName".try_into()?)
    .protocol(EventDrivenPublishSubscribe::<u64>::new())?
    .max_publishers(2)
    .history_size(5)
    .deadline(Duration::from_secs(1))
    .open_or_create()?;

let notifying_publisher = service
    .notifying_publisher_builder()
    .max_loaned_samples(4)
    .create()?;

let listening_subscriber = service
    .listening_subscriber_builder()
    .buffer_size(5)
    .create()?;
```

C++:

```cpp
auto service = node.service_builder(ServiceName::create("My/Funk/ServiceName").value())
                   .protocol(EventDrivenPublishSubscribe<uint64_t> {})
                   .max_publishers(2)
                   .history_size(5)
                   .deadline(iox2::bb::Duration::from_secs(1))
                   .open_or_create()
                   .value();

auto notifying_publisher = service.notifying_publisher_builder().max_loaned_samples(4).create().value();

auto listening_subscriber = service.listening_subscriber_builder().buffer_size(5).create().value();
```

### Example: Accessing the Elementary Ports

A protocol port gives out the elementary ports it is built on. The user is
then responsible for following the behavior of the protocol.

Rust:

```rust
let notifying_publisher = service.notifying_publisher_builder().create()?;

// sends a sample without a notification
notifying_publisher.publisher().send_copy(1234)?;

// sends a notification without a sample
notifying_publisher.notifier().notify()?;

let listening_subscriber = service.listening_subscriber_builder().create()?;

let number_of_samples = listening_subscriber.subscriber().buffer_size();
let deadline = listening_subscriber.listener().deadline();
```

### Example: Communicating without the Protocol

A participant that does not use the protocol opens the services of the protocol
by their name, and uses elementary ports.

Rust:

```rust
let service_name: ServiceName = "My/Funk/ServiceName".try_into()?;

let publish_subscribe = node
    .service_builder(&service_name)
    .publish_subscribe::<u64>()
    .open()?;
let event = node.service_builder(&service_name).event().open()?;

let subscriber = publish_subscribe.subscriber_builder().create()?;
let listener = event.listener_builder().create()?;

listener.blocking_wait(|_| {})?;
while let Some(sample) = subscriber.receive()? {
    println!("received: {}", *sample);
}
```

C++:

```cpp
auto service_name = ServiceName::create("My/Funk/ServiceName").value();

auto publish_subscribe = node.service_builder(service_name).publish_subscribe<uint64_t>().open().value();
auto event = node.service_builder(service_name).event().open().value();

auto subscriber = publish_subscribe.subscriber_builder().create().value();
auto listener = event.listener_builder().create().value();

listener.blocking_wait([](auto) { });
auto sample = subscriber.receive();
while (sample.has_value()) {
    std::cout << "received: " << sample->payload() << std::endl;
    sample = subscriber.receive();
}
```

### Example: Defining a Third-party Protocol

A protocol is a type that creates its protocol builder. The simplest protocol
returns the builder of a messaging pattern, e.g. a protocol for event services
in which every service name is in the namespace `robot`.

Rust:

```rust
struct RobotEvent;

impl ServiceProtocol for RobotEvent {
    type Builder<S: Service> = event::Builder<S>;
    type Error = ServiceNameError;

    fn builder<S: Service>(
        self,
        node: &Node<S>,
        name: &ServiceName,
    ) -> Result<Self::Builder<S>, Self::Error> {
        let robot_name = ServiceName::new(&format!("robot/{name}"))?;
        Ok(node.service_builder(&robot_name).event())
    }
}

let service = node
    .service_builder(&"Emergency/Stop".try_into()?)
    .protocol(RobotEvent)?
    .open_or_create()?;

let notifier = service.notifier_builder().create()?;
```

C++:

```cpp
class RobotEvent {
  public:
    template <ServiceType S>
    auto builder(const Node<S>& node, const ServiceName& name) &&
        -> bb::Expected<ServiceBuilderEvent<S>, bb::SemanticStringError> {
        const auto robot_name_value = std::string("robot/") + name.to_string().unchecked_access().c_str();
        auto robot_name = ServiceName::create(robot_name_value.c_str());
        if (!robot_name.has_value()) {
            return bb::err(robot_name.error());
        }
        return node.service_builder(robot_name.value()).event();
    }
};

auto service = node.service_builder(ServiceName::create("Emergency/Stop").value())
                   .protocol(RobotEvent {})
                   .value()
                   .open_or_create()
                   .value();

auto notifier = service.notifier_builder().create().value();
```

## Implementation

### Crates and Packages

The support for protocols will be part of `iceoryx2` and its language bindings.
The built-in protocols will be separate from them, in the directory
`iceoryx2-userland`:

|      | Support for protocols | Built-in protocols                                   |
| ---- | --------------------- | ---------------------------------------------------- |
| Rust | `iceoryx2`            | `iceoryx2-userland-protocols`                        |
| C    | `iceoryx2-ffi-c-api`  | `iceoryx2-userland-ffi-c-api`, `iceoryx2-userland-c` |
| C++  | `iceoryx2-cxx`        | `iceoryx2-userland-cxx`                              |

The built-in protocols will only use the public API of `iceoryx2`, and the
interfaces that the language bindings provide for protocols. A third-party
protocol in Rust or C++ will be able to use the same API and interfaces.

The built-in protocols will be optional:

* In Rust, by depending on the crate `iceoryx2-userland-protocols`
* In C and C++, with the CMake option `IOX2_FEATURE_PROTOCOLS`, which enables
  the feature `protocols` of `iceoryx2-ffi-c` and adds the two CMake packages

### Support for Protocols

#### Protocols in `iceoryx2`

A protocol will be a type that implements a new trait, `ServiceProtocol`:

```rust
pub trait ServiceProtocol {
    type Builder<S: Service>: PortFactoryBuilder;
    type Error: core::error::Error;

    fn builder<S: Service>(
        self,
        node: &Node<S>,
        name: &ServiceName,
    ) -> Result<Self::Builder<S>, Self::Error>;
}
```

The service builder will get one new function. It will hand the node and the
service name to the protocol, and return the protocol builder:

```rust
impl<S: Service> Builder<S> {
    // ...

    pub fn protocol<P: ServiceProtocol>(self, protocol: P) -> Result<P::Builder<S>, P::Error> {
        // ...
    }
}
```

This is all that `iceoryx2` will know about protocols. The rest of a protocol
will be defined by the protocol itself:

* A protocol will be passed by value, so that it can have its own parameters
* A protocol will receive the node and the service name, and not a service
  builder, so that it can open more than one service and decide their names
* A protocol will define its own protocol builder. `iceoryx2` will only require
  the marker trait `PortFactoryBuilder`, which the builders of the messaging
  patterns will need to implement as well.
* A protocol will define its own error, which it returns when it cannot create
  its protocol builder, e.g. for a service name that it cannot derive

#### Settings as Traits

A protocol that is built on a messaging pattern should offer the settings of
that pattern without needing to manually forward each one. The settings of the
service builders and port builders will therefore move from the builders into
traits:

| Trait                     | Settings of                   |
| ------------------------- | ----------------------------- |
| `PublishSubscribeBuilder` | the publish-subscribe service |
| `PublisherBuilder`        | the publisher                 |
| `SubscriberBuilder`       | the subscriber                |
| `EventBuilder`            | the event service             |
| `NotifierBuilder`         | the notifier                  |
| `ListenerBuilder`         | the listener                  |

Each trait will have one function that returns the builder that the settings
are applied to. Every setting will be a function with a default implementation,
which applies the setting to that builder:

```rust
pub trait PublishSubscribeBuilder<Payload, UserHeader, ServiceType>: Sized {
    fn publish_subscribe_builder_mut(
        &mut self,
    ) -> &mut Builder<Payload, UserHeader, ServiceType>;

    fn max_publishers(mut self, value: usize) -> Self {
        let builder = self.publish_subscribe_builder_mut();
        // ...
        self
    }

    // ...
}
```

The traits will be used in three ways.

The builder of a messaging pattern will implement the one required function
of its trait, and return itself. Its settings will be applied via the default
implementations of the trait:

```rust
impl PublishSubscribeBuilder<Payload, UserHeader, S>
    for publish_subscribe::Builder<Payload, UserHeader, S>
{
    fn publish_subscribe_builder_mut(&mut self) -> &mut Self {
        self
    }
}
```

The protocol builder will contain the builder of each messaging pattern it is
built on. To offer all settings of a messaging pattern, the protocol builder
will implement the one required function of the trait, and return the
contained builder. The settings will be applied to the contained builder via
the default implementations of the trait:

```rust
// my_protocol
pub struct Builder<Payload, UserHeader, S: Service> {
    publish_subscribe: publish_subscribe::Builder<Payload, UserHeader, S>,
    event: event::Builder<S>,
}

impl PublishSubscribeBuilder<Payload, UserHeader, S>
    for my_protocol::Builder<Payload, UserHeader, S>
{
    fn publish_subscribe_builder_mut(
        &mut self,
    ) -> &mut publish_subscribe::Builder<Payload, UserHeader, S> {
        &mut self.publish_subscribe
    }
}
```

Where a protocol needs a setting to behave differently, its protocol builder
will override the function of that setting. The override will replace the
default implementation, so it will apply the setting to the contained builder
itself and add its own behavior, e.g. in a protocol that needs one notifier for
every publisher:

```rust
impl PublishSubscribeBuilder<Payload, UserHeader, S>
    for my_protocol::Builder<Payload, UserHeader, S>
{
    // ...

    fn max_publishers(mut self, value: usize) -> Self {
        self.publish_subscribe = self.publish_subscribe.max_publishers(value);
        self.event = self.event.max_notifiers(value);
        self
    }
}
```

The traits will be part of the prelude. Code that uses a setting without the
prelude will have to import its trait, which will be the only change for
existing users.

#### C Bindings

A built-in protocol will be implemented in Rust, outside of `iceoryx2`, and
will provide its own C functions. These C functions will be built into the
existing library of the C bindings, `libiceoryx2_ffi_c`, for two reasons:

* A library that is built from Rust contains `iceoryx2` and the Rust standard
  library, so a separate library for the protocols would contain a second copy
  of both
* A handle that is created by one library, e.g. a `iox2_node_h`, could not be
  used by the other

Today, the crate `iceoryx2-ffi-c` contains all C functions and builds the
library. With the C functions of a protocol, this would be a cyclic dependency:

* The C functions of a protocol depend on `iceoryx2-ffi-c`, since they accept
  and return its handles
* `iceoryx2-ffi-c` depends on the C functions of the protocol, since it builds
  them into the library

The C functions of `iceoryx2` will therefore be moved out of the crate that
builds the library:

```text
                 iceoryx2-ffi-c
            builds libiceoryx2_ffi_c
              /                  \
             /                    \   feature `protocols`
            v                      v
  iceoryx2-ffi-c-api  <----  iceoryx2-userland-ffi-c-api
  C functions of iceoryx2    C functions of iceoryx2-userland
```

* `iceoryx2-ffi-c-api`, a new crate, will contain the C functions of
  `iceoryx2`
* `iceoryx2-userland-ffi-c-api`, a new crate, will contain the C functions of
  `iceoryx2-userland`. The C functions of the built-in protocols will be the
  first addition to it, behind a feature `protocols`. Further additions to
  `iceoryx2-userland` will provide their C functions in this crate too, each
  behind a separate feature.
* `iceoryx2-ffi-c` will build the library from the C functions of
  `iceoryx2-ffi-c-api` and `iceoryx2-userland-ffi-c-api`, and will contain no C
  functions itself

The C functions of a protocol will have to accept and return the handles of
`iceoryx2`, e.g. a `iox2_sample_h`, which only `iceoryx2-ffi-c-api` can create
and read. `iceoryx2-ffi-c-api` will therefore provide an interface for other
crates:

* One module, `extension`, with Rust functions
* A function for each handle that a protocol has to create from a Rust object,
  e.g. the handle of a `Sample`, and for each handle whose Rust object a
  protocol has to use, e.g. the `Subscriber` of a `iox2_subscriber_h_ref`
* The interface will be limited to the handles that the built-in protocols need

For users of the C bindings, nothing will change: the name of the library, its
CMake targets and the header `iox2/iceoryx2.h` will stay. The C functions of
the protocols will be declared in a separate header.

#### C++ Bindings

A protocol in C++ will be a class with a function `builder()`, which receives
the node and the service name and returns the protocol builder:

```cpp
class MyProtocol {
  public:
    template <ServiceType S>
    auto builder(const Node<S>& node, const ServiceName& name) && -> MyProtocolBuilder<S>;
};
```

The service builder will get one new function, which hands the node and the
service name to the protocol and returns the protocol builder:

```cpp
template <ServiceType S>
class ServiceBuilder {
  public:
    // ...

    template <typename Protocol>
    auto protocol(Protocol&& protocol) && -> decltype(auto) {
        return std::forward<Protocol>(protocol).template builder<S>(*m_node, m_service_name);
    }
};
```

A protocol will be passed by value, and its protocol builder will be a class of
the protocol. A protocol that can fail to create its protocol builder will
return an `Expected` from `builder()`.

A protocol will be provided in C++ in one of two ways:

* A protocol that is defined in C++ will use the C++ bindings to open its
  services, and will decide their names, messaging patterns, settings and
  attributes. It will need nothing besides the new function of the service
  builder.
* A protocol that is defined in Rust will have C++ classes that call the C
  functions of the protocol. These classes will have to return the types of the
  C++ bindings, e.g. a `Sample`, which only the C++ bindings can create from a
  handle.

For protocols that are defined in Rust, the C++ bindings will therefore provide
an interface:

* One header, `iox2/extension.hpp`, with free functions in the namespace
  `iox2::extension`
* A function for each type that a protocol has to create from a handle, e.g.
  `make_sample()`, and for each type whose handle a protocol has to pass to a
  C function, e.g. `handle()` for an `AttributeVerifier` and `release_handle()`
  for a `ServiceBuilder`
* Each function will be a friend of the one class it creates or reads, so that
  no class exposes its handle publicly

For users of the C++ bindings, nothing will change besides the new function
of the service builder.

### The Event-Driven Publish-Subscribe Protocol

#### Services and Ports

The protocol will use two services with the same service name, which is the
name that is passed to the service builder:

* a publish-subscribe service, which transports the samples
* an event service, which transports the notifications

It will provide two protocol ports:

| Protocol port         | Built on                     | Behavior               |
| --------------------- | ---------------------------- | ---------------------- |
| `NotifyingPublisher`  | a `Publisher`, a `Notifier`  | notifies on every send |
| `ListeningSubscriber` | a `Subscriber`, a `Listener` | can wait for samples   |

```text
 NotifyingPublisher                               ListeningSubscriber
+--------------------+                           +---------------------+
|  Publisher  -------|--- publish-subscribe ---->|-----  Subscriber    |
|  Notifier   -------|--------- event ---------->|-----  Listener      |
+--------------------+                           +---------------------+
```

A `NotifyingPublisher` will first send the sample and then the notification,
so that a sample is available when a `ListeningSubscriber` wakes up. A
`ListeningSubscriber` will be attachable to a `WaitSet`, and receiving from it
will return the `Sample` of `iceoryx2`.

Sending and notifying will be two separate steps, also with the thread-safe
service types. Every sample will be followed by a notification, but a
`ListeningSubscriber` may wake up once for several samples.

A sample that is loaned from a `NotifyingPublisher` will be a
`NotifyingSampleMut`, which can only be sent with `send_and_notify()`. A
sample can therefore not be sent without its notification.

In Rust, the port factory of the protocol will give out the port factories of
the two services, so that a participant can create elementary ports on them.

#### Settings

The protocol builder will contain the builders of its two services:

```rust
pub struct Builder<Payload, UserHeader, S> {
    publish_subscribe: publish_subscribe::Builder<Payload, UserHeader, S>,
    event: event::Builder<S>,
    max_publishers: Option<usize>,
    // ...
}
```

The protocol will offer all settings of the services and ports it is built on:

* The settings of the publish-subscribe service and of the event service, on
  the protocol builder. `max_nodes` will apply to both services
* The settings of the publisher and of the notifier, on the builder of the
  notifying publisher
* The settings of the subscriber and of the listener, on the builder of the
  listening subscriber

A notifying publisher contains a publisher and a notifier, and a listening
subscriber contains a subscriber and a listener. The event service therefore
has to support at least as many notifiers as the publish-subscribe service
supports publishers, and at least as many listeners as it supports
subscribers. The protocol will ensure this with two rules:

* When `max_notifiers` is not set, it will be the `max_publishers` of the
  publish-subscribe service. When `max_listeners` is not set, it will be the
  `max_subscribers`
* When `max_notifiers` is set to less than `max_publishers`, or `max_listeners`
  to less than `max_subscribers`, opening or creating the services will fail

For the first rule, the protocol builder has to know which value was set for
`max_publishers` and `max_subscribers`. The default implementation of a setting
only applies the value to the contained builder. The protocol builder will
therefore override these two settings and store the value as well:

```rust
    fn max_publishers(mut self, value: usize) -> Self {
        // ...
        self.max_publishers = Some(value);
        self
    }
```

When the services are opened or created, the stored values will be applied to
the event service, unless `max_notifiers` or `max_listeners` was set.

#### C and C++ Bindings

The behavior of the protocol will be implemented once, in Rust. For C, the
protocol will provide C functions that call the Rust ports. For C++, it will
provide classes that call these C functions:

```text
  C++ classes      NotifyingPublisher, ListeningSubscriber, ...
       |
       v
  C functions      iox2_notifying_publisher_*, iox2_listening_subscriber_*, ...
       |
       v
  Rust ports       NotifyingPublisher, ListeningSubscriber, ...
```

In C, the protocol will be selected with a separate function,
`iox2_service_builder_event_driven_pub_sub()`, which takes the handle of the
service builder and returns the handle of the protocol builder.

The bindings of the protocol will follow the bindings of the elementary ports:

* The names of the functions and classes, and the handling of handles
* The error enums, with a value for each value in Rust and a function that
  returns its string
* The types that are shared with the elementary ports, e.g. a
  `ListeningSubscriber` will return the `iox2_sample_h` in C and the `Sample` in
  C++

The C functions will be part of `libiceoryx2_ffi_c` when the feature
`protocols` is enabled. Their header and the C++ classes will be installed by
two new CMake packages, `iceoryx2-userland-c` and `iceoryx2-userland-cxx`.

## Certification & Safety-Critical Usage

A protocol will add no mechanism to `iceoryx2`. It will be built on elementary
ports, and will have their properties with regard to real-time suitability and
zero-trust deployments. Three points are specific to protocols:

* **A protocol is not enforced.** The services of a protocol do not know that
  a protocol is used. A participant can use elementary ports on them, and can
  then break the behavior of the protocol, e.g. by sending a sample without a
  notification. A participant that relies on a protocol has to trust all
  participants of its services to follow it
* **Sending and notifying are two steps.** When a `NotifyingPublisher` fails
  or its process is terminated between the two steps, a sample is left without
  its notification. A `ListeningSubscriber` that must not miss a sample should
  not rely on notifications alone, and can e.g. use the deadline of the event
  service to wake up regularly
* **The built-in protocols are outside of the core.** They will be optional
  and in separate crates, and will not be part of the certification scope of
  `iceoryx2`

## Milestones

### Milestone 1 – Builder Settings as Traits

Move the settings of the service builders and port builders into traits, so
that a protocol can offer the settings of the services and ports it is built
on.

* `PublishSubscribeBuilder` and `EventBuilder` for the service builders
* `PublisherBuilder`, `SubscriberBuilder`, `NotifierBuilder` and
  `ListenerBuilder` for the port builders
* Include all of them in the prelude

**Results:**

No change in behavior. Verified via the existing tests.

### Milestone 2 – Protocol Support in the Service Builder

* The trait `ServiceProtocol`, which a protocol implements to provide its
  builder
* `Builder::protocol()`, which selects a protocol on the service builder

**Results:**

A protocol can be selected on the service builder in place of a messaging
pattern. Verified via tests.

### Milestone 3 – Event-Driven Publish-Subscribe Protocol

Add the crate `iceoryx2-userland-protocols` with the protocol
`EventDrivenPublishSubscribe`.

* Its builder opens or creates a publish-subscribe service and an event service
  with the same name and applies settings to both
* `NotifyingPublisher`, which sends a sample and a notification in one call
* `ListeningSubscriber`, which receives samples and can be attached to a `WaitSet`
* Advanced API to access the elementary ports of the protocol ports, and the
  port factories of the two services

**Results:**

The event-driven publish-subscribe protocol can be used from Rust. It sends a
notification with every sample, and drives receiving threads via listeners.
Verified via tests.

### Milestone 4 – Rust Examples

* `third_party_service_protocol` defines a protocol that opens an event service
  and adds a namespace to the service name
* `event_driven_publish_subscribe_protocol` has a publisher that sends a sample
  with a notification every second, and a subscriber that waits for the
  samples on a `WaitSet`

**Results:**

Rust examples for defining a protocol and for using the event-driven
publish-subscribe protocol

### Milestone 5 – Protocol Support in the C Bindings

Refactor the C bindings so that `libiceoryx2_ffi_c` can be built from the C
functions of more than one crate.

* Split `iceoryx2-ffi-c` into two crates: a new crate `iceoryx2-ffi-c-api` for
  the existing C functions, and `iceoryx2-ffi-c`, which composes the library
  from all crates that provide C functions
* Add an interface to `iceoryx2-ffi-c-api` for the other crates, so that their
  C functions can accept and return the handles of `iceoryx2`, e.g.
  `iox2_sample_h`

**Results:**

No change in behavior. Verified via the existing tests.

### Milestone 6 – C Bindings of the Event-Driven Publish-Subscribe Protocol

Add a new crate `iceoryx2-userland-ffi-c-api` with the C functions of the
protocol, and include that crate in `libiceoryx2_ffi_c` behind the feature
flag `protocols`.

* C functions for the builder, the port factory, the notifying publisher, the
  listening subscriber and the loaned samples of the protocol
* The header `iox2/protocols.h`, generated for the crate
* The CMake package `iceoryx2-userland-c` and the CMake option
  `IOX2_FEATURE_PROTOCOLS`

**Results:**

The event-driven publish-subscribe protocol can be used from C. Verified via
tests.

### Milestone 7 – C Example

* `event_driven_publish_subscribe_protocol` has a publisher that sends a sample
  with a notification every second, and a subscriber that waits for the
  samples on a waitset

**Results:**

C example for using the event-driven publish-subscribe protocol

### Milestone 8 – Protocol Support in the C++ Bindings

* `ServiceBuilder::protocol()`, which selects a protocol on the service builder
* Add an interface for the C++ bindings of a protocol that is defined in Rust,
  so that its classes can pass and return the types of the C++ bindings, e.g.
  `Sample`

**Results:**

A protocol can be defined in C++ and selected on the C++ service builder in
place of a messaging pattern. The C++ bindings of a protocol that is defined in
Rust can return the types of the C++ bindings from their ports. Verified via
tests.

### Milestone 9 – C++ Bindings of the Event-Driven Publish-Subscribe Protocol

Add a new CMake package `iceoryx2-userland-cxx` with the classes of the
protocol built with the C functions of the protocol.

* `EventDrivenPublishSubscribe`, its builder and its port factory
* `NotifyingPublisher`, with its loaned samples
* `ListeningSubscriber`, which can be attached to a `WaitSet`

**Results:**

The event-driven publish-subscribe protocol can be used from C++. Verified via
tests.

### Milestone 10 – C++ Examples

* `third_party_service_protocol` defines a protocol that opens an event service
  and adds a namespace to the service name
* `event_driven_publish_subscribe_protocol` has a publisher that sends a sample
  with a notification every second, and a subscriber that waits for the
  samples on a `WaitSet`

**Results:**

C++ examples for defining a protocol and for using the event-driven
publish-subscribe protocol

### Milestone 11 – Python Bindings of the Event-Driven Publish-Subscribe Protocol

Add the classes of the protocol to the Python bindings, behind a feature flag.

* The builder and the port factory of the protocol
* The notifying publisher, with its loaned samples
* The listening subscriber, which can be attached to a waitset

**Results:**

The event-driven publish-subscribe protocol can be used from Python. Verified
via tests.

### Milestone 12 – Python Example

* `event_driven_publish_subscribe_protocol` has a publisher that sends a sample
  with a notification every second, and a subscriber that waits for the
  samples on a waitset

**Results:**

Python example for using the event-driven publish-subscribe protocol

## Not Doing

The following will not be done until a need arises.

### Definition of Protocols in Python

It will be possible to define protocols in Rust and in C++, but not in Python.

Protocols that are defined in C++ will only be usable from C++.

### Access to the Elementary Ports in C and C++

A handle of `iceoryx2` owns the object it refers to, and cannot refer to an
object that is part of another object. In C and C++, the following will
therefore not be provided:

* A protocol port will not give out its elementary ports
* The port factory of a protocol will not give out the port factories of its
  services

An application can still use elementary ports on the services of a protocol,
by opening these services by their name.

## Follow-up Work

The following work is not part of the initial implementation. Each item is
expected to be done in a separate issue.

### Settings as Traits for Request-Response and Blackboard

The settings of the request-response and of the blackboard messaging pattern
will stay on their builders. A protocol will be able to use these messaging
patterns, but will have to repeat every setting that it offers. Their settings
will move into traits when a built-in protocol offers them, or as part of the
[generic service builder API](#generic-service-builder-api).

### Generic Service Builder API

With the current shape of the `iceoryx2` service builders, implementation of
protocols involves a lot of boilerplate code. This could be simplified by
refactoring the service builder API to be more generic.

This task is however not trivial.

For this first protocol, the shape of the `iceoryx2` API will remain as-is to
prioritize the validation of the mechanism. One change will be made towards a
more generic API: the settings of the publish-subscribe and event builders, and
of the builders of their ports, will move into traits, so that a protocol can
offer them without repeating each one.

Generalization to improve the ergonomics of implementing protocols is left to a
subsequent step. An existing protocol implementation will also make it easier
to identify a general shape for the core API.

### Language Bindings for Third-party Protocols

The C functions of a protocol have to be part of `libiceoryx2_ffi_c`, since an
application can only contain one library that is built from `iceoryx2`. The
built-in protocols will be included in the library behind a feature flag.

A mechanism to add the C functions of a third-party protocol to the library
will not be part of the initial implementation. Such a mechanism could follow
the customization of the service types of the language bindings, where a
placeholder crate is replaced by a third-party crate when the library is built.

A third-party protocol that is defined in Rust will therefore only be usable
from Rust. A third-party protocol that shall be usable from C++ will have to be
defined in C++.

### Flatbuffer Payloads

Support for flatbuffer payloads is a decision left to protocol implementations.
Protocols can choose to expose the associated functions via the protocol, or
not.

The event-driven publish-subscribe protocol will not support flatbuffer
payloads in the initial implementation.
