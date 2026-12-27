# User Trigger

> [!CAUTION]
> The WaitSet wakes up as long as the user trigger is notified. If the
> notification is not consumed with `UserTrigger::reset()` in the callback,
> the WaitSet will immediately wake up the process again, potentially causing
> an infinite loop and leading to 100% CPU usage.

This example demonstrates how a `UserTrigger` wakes up a `WaitSet` from
another thread of the same process. The main thread attaches the user
trigger to a `WaitSet` and waits, while a second thread notifies the user
trigger once per second. Every wake-up is printed.

## How to Build

Before proceeding, all dependencies need to be installed. You can find
instructions in the [C++ Examples Readme](../README.md).

First you have to build the C++ examples:

```sh
cmake -S . -B target/ff/cc/build -DBUILD_EXAMPLES=ON
cmake --build target/ff/cc/build
```

## How to Run

To see the example in action, open a terminal and enter:

```sh
./target/ff/cc/build/examples/cxx/user_trigger/example_cxx_user_trigger
```

## Technical Details

The `UserTrigger` is created with `Node::create_user_trigger()` and attached
to the `WaitSet` with `WaitSet::attach_notification()`, like a `Listener`.
Any number of `UserTrigger::notify()` calls before a reset are reported as one
wake-up, and `UserTrigger::reset()` returns `true` when the user trigger was
notified since the last reset.
