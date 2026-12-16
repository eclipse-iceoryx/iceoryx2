# SDK integration tests

This directory is proposed for tests that exercise the SDK across real
processes. Unlike the examples, these tests are not tutorials.

## IPC startup

The runner starts isolated publishers and subscribers behind a barrier, then
opens the same service from two fresh processes. The default SDK end-to-end
run includes a two-round smoke test without process termination:

```sh
just test-e2e sdk --category integration-tests
```

For the opt-in crash test, build the helper and run the Python driver from the
repository root:

```sh
cargo build --locked -p iceoryx2-integration-tests --features std
python3 iceoryx2/integration-tests/ipc_startup_stress/run.py \
    target/debug/ipc_startup_stress_child --rounds 30 --keep-going \
    --output ipc-crash-results
```

On Windows, use `python` if needed and append `.exe` to the helper path.
By default the driver attempts to terminate half of each group of eight
children, during service startup. It kills only children it starts and uses
a unique resource prefix in every run. Use `--kill-count 0` for a control run.
The fault-injection run is not part of routine CI and may expose the startup
race tracked in [#2338][issue] until [#2339][fix] lands.

Use an empty output directory. Each run saves a JSON summary and per-process
logs. Check `post_kill_probe_failures` separately from failures in participants
racing a terminated creator. An unexpected child failure, or a requested fault
run with no forced terminations, produces a nonzero exit status.

[issue]: https://github.com/eclipse-iceoryx/iceoryx2/issues/2338
[fix]: https://github.com/eclipse-iceoryx/iceoryx2/pull/2339
