# User Trigger

> [!CAUTION]
> The WaitSet wakes up as long as the user trigger is notified. If the
> notification is not consumed with `iox2_user_trigger_reset()` in the callback,
> the WaitSet will immediately wake up the process again, potentially causing
> an infinite loop and leading to 100% CPU usage.

This example demonstrates how a user trigger wakes up a `WaitSet` from
another thread of the same process. The main thread attaches the user
trigger to a `WaitSet` and waits, while a second thread notifies the user
trigger once per second. Every wake-up is printed.

## How to Build

Before proceeding, all dependencies need to be installed. You can find
instructions in the [C Examples Readme](../README.md).

First you have to build the C examples:

```sh
cmake -S . -B target/ff/cc/build -DBUILD_EXAMPLES=ON -DBUILD_CXX=OFF
cmake --build target/ff/cc/build
```

## How to Run

To see the example in action, open a terminal and enter:

```sh
./target/ff/cc/build/examples/c/user_trigger/example_c_user_trigger
```

## Technical Details

The user trigger is created with `iox2_node_create_user_trigger()` and
attached to the `WaitSet` with `iox2_waitset_attach_notification()` and the
file descriptor from `iox2_user_trigger_get_file_descriptor()`, like a
listener. Any number of `iox2_user_trigger_notify()` calls before a reset are
reported as one wake-up, and `iox2_user_trigger_reset()` reports whether the
user trigger was notified since the last reset.
