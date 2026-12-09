# Frequently Asked Questions - iceoryx Developer Edition

## Set `LogLevel::Trace` as default

During development, a detailed log output is often required. Therefore, the log
level should default to `LogLevel::Trace`. All iceoryx2 examples use the call
`set_log_level_from_env_or(LogLevel::Info)` to allow overriding the default.

Users can override the log level in the following ways:

1. **Environment variable**
   Set the variable in the terminal:
   ```bash
   export IOX2_LOG_LEVEL="Trace"
   ```

2. **Cargo environment configuration**
   Define `IOX2_LOG_LEVEL` in `$GITROOT$/.cargo/config.toml` or globally in
   `~/.cargo/config.toml` by adding:

   ```toml
   [env]
   IOX2_LOG_LEVEL = "Trace"
   ```

## Tests marked with `#[should_panic]` attribute do not panic in release builds

This usually happens when the panic is triggered via a `debug_assert` macro.
This macro is not active when the `-C debug-assertions` flag is not set, which
is the case for release builds.
To fix this problem, just add a `#[cfg(debug_assertions)]` to the test.

```rs
#[test]
#[should_panic]
#[cfg(debug_assertions)]
fn accessing_uninitialized_foo_fails() {
    // ...
}
```

## The bazel build fails with an error mentioning `crate_index`, `manifest` and `Cargo.toml`

The error looks similar to this:

```ascii
An error occurred during the fetch of repository 'crate_index'
...
Error computing the main repository mapping: no such package '@@crate_index//'
...
Error: Some manifests are not being tracked. Please add the following labels to the `manifests` key: {
    "//iceoryx2-foo/bar:Cargo.toml",
}
```

It seems a new crate is added to the root `Cargo.toml` and bazel is complaining
that it is not added to the `WORKSPACE.bazel` file for the `crate_index` target.

## The bazel build fails to find a Cargo.toml file for a newly added crate

Assuming a new crate `bar` located in directory `iceoryx2-foo`, the end of the
error message will be in the form:

```ascii
ERROR: Couldn't execute `cargo metadata` with manifest ...
Caused by:
        failed to read `/home/runner/.bazel/sandbox/processwrapper-sandbox/2/execroot/_main/iceoryx2-foo/bar/Cargo.toml`\n\nCaused by:\n  No such file or directory (os error 2)\n"
```

This is fixed by adding the new crate to the `filegroup` in `BUILD.bazel` in
the project root.

## The bazel build fails to build the crate index

An error in this form:

```ascii
--stderr:
thread 'main' panicked at external/crate_index__ring-0.17.14/build.rs:287:43:
called `Option::unwrap()` on a `None` value
```

may be due to an out-of-date `rules_rust` being used by the bazel build.
Updating to a newer version may resolve the issue.

## Running loom tests

Run the allowlisted Loom tests with `just verify sdk loom`.

Loom tests are built with the `loom` cfg flag, which replaces the atomics and
the `UnsafeCell` of `iceoryx2-bb-concurrency` with their loom counterparts in
every crate of the build. Use `--tests` to skip the doc tests, since they
would use loom atomics outside of `loom::model` and panic. The regular tests
of the lock-free crate are compiled out under loom:

```sh
RUSTFLAGS="--cfg loom" cargo test -p iceoryx2-bb-lock-free --release --tests
```

Use `cfg(loom)` and not `cfg(all(test, loom))` to select the loom code, since
`test` is only set for the crate under test and not for its dependencies.

## Loom tests fail with errors related to `const fn`

Loom does not support `const fn`. Provide a non-const version for loom tests
using conditional compilation:

```rust
#[cfg(not(loom))]
pub const fn new() -> Self { /* ... */ }

#[cfg(loom)]
pub fn new() -> Self { /* ... */ }
```

This allows the codebase to maintain `const fn` for regular builds while
providing a non-const version specifically for loom tests.

## Running Kani proofs

Install [Z3](https://github.com/Z3Prover/z3) and make sure `z3` is on your `PATH`.
CI installs Z3 5.5.0 using the `z3-solver==5.5.0.0` wheel in a virtual environment.

Install the same [Kani](https://model-checking.github.io/kani/install-guide.html)
version as CI and run the allowlisted proofs from the repository root:

```sh
cargo install --locked kani-verifier --version 0.68.0
cargo kani setup
just verify sdk kani
```

Kani sets `cfg(kani)` and provides the `kani` crate when it builds the proof
harnesses. To run just the `math::align` proof:

```sh
just verify sdk kani -- --harness align_returns_the_least_representable_multiple
```

The proof checks every nonzero alignment and every input whose rounded-up value
fits in `usize` on the verification target. It specifies the expected result
using the previous multiple and the remainder.

## Updating dependencies in lock files

The iceoryx2 repository contains lock files to pin dependencies
to a specific version:

Cargo: `Cargo.lock`
Bazel: `MODULE.bazel.lock`, `examples/bazel/MODULE.bazel.lock`, and `Cargo.Bazel.lock`
Python Poetry: `iceoryx2-ffi/python/poetry.lock` and `doc/api/python/poetry.lock`

Reason to update dependencies in there could be security issues or bugs.
Developers should create an issue for this based on the
template `Update iceoryx2 Dependency`.
To avoid conflicts with the supported minimum Rust version
it is recommended to update only the dependency of interest
instead of updating all of them and pin to a specific version.

For Cargo the `cargo update` command is the right tool.
Example with `tracing-subscriber` dep:

```sh
cargo update tracing-subscriber --precise 0.3.22
```

Bazel has a `Cargo.Bazel.lock` that contains the checksum
of the ``Cargo.lock` so that this needs to be synced:

```sh
CARGO_BAZEL_REPIN=1 bazel build //...
```

Every update for a dependency in Cargo must be synced with
the `Cargo.Bazel.lock` file.

For python the poetry lock files can be updated:

```sh
poetry --project iceoryx2-ffi/python update urllib3
poetry --project doc/api/python update urllib3
```

## Troubleshooting CI failures

iceoryx2 supports a lot of platforms. This can lead to CI failures on a platform
the developer does not natively run, e.g. a failure on FreeBSD while developing
on Linux.

Most of the platforms can be cross compiled. This means that at least build
issues can be fixed by adding the respective Rust targets and cross-compiling.

These are the target triplets that can be used for cross-compiling.

<!-- markdownlint-disable MD044 The target triplet and must not be capitalized -->
* x86_64-apple-darwin
* x86_64-linux-android
* x86_64-linux-gnu
* x86_64-linux-musl
* x86_64-pc-windows-msvc
* x86_64-unknown-freebsd
<!-- markdownlint-enable MD044 -->

The target can be installed with `rustup target add <target-triplet>`.

In order to cross-compile iceoryx2 the target needs to be specified.

```sh
cargo build -p iceoryx2 --target <target-triplet>
```

Note: Without specifying a linker for the respective target, only library crates
will build.

With clippy, the `just` scripts can also be used to check the whole workspace
without specifying a linker for the target.

```sh
just verify sdk clippy -- --target <target-triplet>
```

## Crate names

When adding a new crate to iceoryx2 it is recommended
to use short names for the crates itself and the path to it.
Reason is that iceoryx2
needs to be compatible with many platforms where possible restrictions
on the filesystem apply:
[https://github.com/eclipse-iceoryx/iceoryx2/issues/1708](https://github.com/eclipse-iceoryx/iceoryx2/issues/1708)
The "iceoryx2-" prefix must be set in the crate name
(especially when the crate will be published to crates.io) to make
visible that it belongs to the iceoryx2 project. Abbreviations are allowed.

## Failing no-std tests

If you encounter errors in `no_std` tests related to serialization, such as
`ServiceConfigCouldNotbeCreated`, check if you introduced `serde` attributes
like `flatten` - they may not be supported by Postcard.
