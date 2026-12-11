# Android named shared memory

Android does not implement POSIX `shm_open` or provide a general `/dev/shm`
namespace. This backend implements named shared memory with regular files and
`MAP_SHARED` mappings in a caller-provided private directory.

Before starting any IPC threads, set `IOX2_ANDROID_SHM_DIRECTORY` to an existing
absolute directory owned by the process UID, with permission mode 0700. For an
Android application, use a dedicated subdirectory of `Context.getFilesDir()`.
All participating processes must use the same directory and Android UID. This
does not provide communication between independently sandboxed Android apps.

The backend does not create or guess a directory. It opens the configured
directory with `O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`, validates ownership and
permissions, and resolves object names relative to its descriptor. Object names
must be a single nonempty filename, optionally preceded by `/`. Traversal names,
interior slashes and final symlinks are rejected. Descriptors close on exec.
Exclusive creation and unlink semantics are supplied by `openat` and `unlinkat`;
existing mappings remain usable after unlink. Files consume filesystem/page-cache
resources and remain until unlinked. This is not an ashmem/memfd implementation.

The IPC configuration's `global.root-path` must also point to writable
application storage. Changing that metadata directory alone does not configure
the shared-memory directory.

The harness-free `android_shared_memory_tests` executable launches a child
process and verifies both directions of mapped writes, exclusive creation,
enumeration, unlink lifetime, errno preservation, name validation, symlink
rejection, private-directory enforcement and close-on-exec. Cross-compile it
with the Android NDK, push it to the phone, and run it under the same UID as its
private directory:

```sh
cargo test -p iceoryx2-pal-posix --test android_shared_memory_tests \
  --target aarch64-linux-android --no-run
adb push PATH_TO_TEST_EXECUTABLE /data/local/tmp/iox2-shm-tests
adb shell chmod 755 /data/local/tmp/iox2-shm-tests
adb shell 'mkdir -p /data/local/tmp/iox2-test-shm && chmod 700 /data/local/tmp/iox2-test-shm'
adb shell 'IOX2_ANDROID_SHM_DIRECTORY=/data/local/tmp/iox2-test-shm /data/local/tmp/iox2-shm-tests'
```

The shell paths above are test-only; applications use their own private storage.
The existing Android mutex robustness/protocol stubs are not changed by this
patch. Owner-death recovery requires separate platform work and validation.

Validation on a physical Android arm64 phone included this standalone regression
executable built against upstream main, followed by an iceoryx2 0.10.1 Zenoh
tunnel test with Windows (25 request/reply pairs over Wi-Fi). An opt-in Visible
Dave application integration also delivered local desktop IPC Play/Pause
commands through embedded tunnels to the actual Android e_midi 0.2.0 player;
both application logs confirmed playback progress and pause. This validates
command delivery, not synchronized musical scheduling or owner-death recovery.

Subsequent application testing exercised scheduled starts, group turns/unison,
and joining playback already in progress through the tunnel, with WASM using
the application's WebSocket gateway. The isolated application branch and
controlled direct-Zenoh/tunnel comparison are available at:

- https://github.com/davehorner/1-visible-dave/tree/experiment/iceoryx2-zenoh-comparison
- https://github.com/davehorner/1-visible-dave/blob/experiment/iceoryx2-zenoh-comparison/docs/transport-comparison.md

The comparison found higher CPU use and repeated desktop private-memory growth
in the current application tunnel integration. Those observations have not been
attributed to this shared-memory backend. Direct Zenoh remains the application's
default; the tunnel is experimental. These tests do not establish owner-death
recovery, independent-app IPC, or screen-off/Doze reliability.
