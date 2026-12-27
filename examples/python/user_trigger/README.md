# User Trigger

> [!CAUTION]
> The WaitSet wakes up as long as the user trigger is notified. If the
> notification is not consumed with `UserTrigger.reset()` after the wake-up,
> the WaitSet will immediately wake up the process again, potentially causing
> an infinite loop and leading to 100% CPU usage.

This example demonstrates how a `UserTrigger` wakes up a `WaitSet` from
another thread of the same process. The main thread attaches the user
trigger to a `WaitSet` and waits, while a second thread notifies the user
trigger once per second. Every wake-up is printed.

## How to Build

Before proceeding, a virtual environment with all dependencies needs to be
created. You can find the detailed instructions in the
[Python Examples Readme](../README.md).

```sh
poetry --project iceoryx2-ffi/python install
```

Then, the iceoryx2 python bindings can be built and installed into the virtual
environment:

```sh
poetry --project iceoryx2-ffi/python run maturin develop --manifest-path iceoryx2-ffi/python/Cargo.toml --target-dir target/ff/python
```

## How to Run

To see the example in action, open a terminal and enter:

```sh
poetry --project iceoryx2-ffi/python run python examples/python/user_trigger/user_trigger.py
```

## Technical Details

The `UserTrigger` is created with `Node.create_user_trigger()` and attached
to the `WaitSet` with `WaitSet.attach_notification_user_trigger()`. Any number
of `UserTrigger.notify()` calls before a reset are reported as one wake-up,
and `UserTrigger.reset()` returns `True` when the user trigger was notified
since the last reset.
