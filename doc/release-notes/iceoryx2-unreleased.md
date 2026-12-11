<!-- markdownlint-disable MD013 The new format requires longer lines -->

# iceoryx2 v?.?.?

## [v?.?.?](https://github.com/eclipse-iceoryx/iceoryx2/tree/v?.?.?)

[Full Changelog](https://github.com/eclipse-iceoryx/iceoryx2/compare/v?.?.?...v?.?.?)

### Features

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#1](https://github.com/eclipse-iceoryx/iceoryx2/issues/1) Example text

### Bugfixes

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#233](https://github.com/eclipse-iceoryx/iceoryx2/issues/233) Give the shared C library on macOS the install name `@rpath/libiceoryx2_ffi_c.dylib` so that an installed copy no longer depends on the build directory
* [#1992](https://github.com/eclipse-iceoryx/iceoryx2/issues/1992) Support the QNX 8.0 targets of current Rust (`target_os = "qnx"`)
* [#1992](https://github.com/eclipse-iceoryx/iceoryx2/issues/1992) Generate the QNX bindings and build the C helpers with `qcc` when cross-compiling
* [#1992](https://github.com/eclipse-iceoryx/iceoryx2/issues/1992) Use an 8mb default thread stack when the stack limit is unlimited
* [#1992](https://github.com/eclipse-iceoryx/iceoryx2/issues/1992) Keep `FileDescriptorSet` within `FD_SETSIZE` and raise `FD_SETSIZE` to 1024 on QNX
* [#1992](https://github.com/eclipse-iceoryx/iceoryx2/issues/1992) Limit unix domain socket paths to the size of `sun_path` (104 bytes on QNX)

### Refactoring

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#1](https://github.com/eclipse-iceoryx/iceoryx2/issues/1) Example text

### Workflow

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#1](https://github.com/eclipse-iceoryx/iceoryx2/issues/1) Example text

### New API features

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#1](https://github.com/eclipse-iceoryx/iceoryx2/issues/1) Example text

### API Breaking Changes

1. Example

   ```rust
   // old
   let fuu = hello().is_it_me_you_re_looking_for()

   // new
   let fuu = hypnotoad().all_glory_to_the_hypnotoad()
   ```

<!-- markdownlint-enable MD013 -->
