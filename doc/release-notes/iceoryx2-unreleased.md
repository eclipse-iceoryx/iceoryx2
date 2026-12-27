<!-- markdownlint-disable MD013 The new format requires longer lines -->

# iceoryx2 v?.?.?

## [v?.?.?](https://github.com/eclipse-iceoryx/iceoryx2/tree/v?.?.?)

[Full Changelog](https://github.com/eclipse-iceoryx/iceoryx2/compare/v?.?.?...v?.?.?)

### Features

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#2001](https://github.com/eclipse-iceoryx/iceoryx2/issues/2001) Add listener traversal and single-listener notification APIs to C, C++, and Python bindings, with request-response event examples for C++ and Python

### Bugfixes

<!--
    NOTE: Add new entries sorted by issue number to minimize the possibility of
    conflicts when merging.
-->

* [#233](https://github.com/eclipse-iceoryx/iceoryx2/issues/233) Give the shared C library on macOS the install name `@rpath/libiceoryx2_ffi_c.dylib` so that an installed copy no longer depends on the build directory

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

* [#2001](https://github.com/eclipse-iceoryx/iceoryx2/issues/2001) Add retainable listener keys, callback-scoped mono notifiers, and listener names for filtering

### API Breaking Changes

1. Example

   ```rust
   // old
   let fuu = hello().is_it_me_you_re_looking_for()

   // new
   let fuu = hypnotoad().all_glory_to_the_hypnotoad()
   ```

<!-- markdownlint-enable MD013 -->
