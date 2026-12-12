<!-- Copyright (c) 2026 Contributors to the Eclipse Foundation; SPDX-License-Identifier: Apache-2.0 OR MIT -->

# IPC startup crash reproducer

Build and run from the repository root:

```sh
cargo build -p example --example ipc_startup_stress_child
python3 examples/rust/ipc_startup_stress/run.py target/debug/examples/ipc_startup_stress_child --rounds 30 --keep-going --output ipc-crash-results
```

On Windows append `.exe` to the executable name and use `python` if appropriate.
Each round starts eight isolated participants behind a barrier before service
opening and forcibly kills four while opening begins. Two fresh probes then
attempt the same service. Surviving participants verify publisher/subscriber
traffic. JSONL phase reports and stderr are preserved per child.

Use `--kill-count 0` for the normal-exit control. A fresh output directory is
required. Only child PIDs launched by the runner are killed. Every run uses a
unique `iox2_stress_` resource prefix and `stress_` service names; it never uses
a live application's IPC namespace or forcibly removes its resources.

The child has no audio/UI dependency and no fallback service names. It records
process start, node creation, service opening, connection, and message counts.
Unexpected errors are retained, including transient `DoesNotExist` from openers
racing with a killed creator. Check fresh probe results separately to distinguish
bounded concurrent-open failures from persistent `HangsInCreation`.

Windows results on upstream main before the fix: 301 starts, 120 intentional
kills, 18 HangsInCreation failures in fresh probes plus 48 DoesNotExist failures.
With atomic static-file publication: 301 starts, 120 kills, zero fresh-probe
failures and eight transient DoesNotExist errors in concurrent openers. The
no-kill control completed 301 starts without errors.

The deterministic CAL regression abandons a staging file after write/sync and
before initialization is finalized, then verifies that the public name remains
available. Explicit `create_locked` intentionally continues to reserve its name
and retains its existing abandonment semantics.

A process killed before publication can leave an unpublished `.creation_tmp`
file. These files are excluded from public static-storage listings and cannot
block a new service. This change does not automatically remove old unfinished
files made by previous releases or add a global temporary-file sweep.
