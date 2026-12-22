# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache Software License 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
# which is available at https://opensource.org/licenses/MIT.
#
# SPDX-License-Identifier: Apache-2.0 OR MIT

# =============================================================================
# Verify Recipes
# =============================================================================

[no-exit-message]
[private]
_parse-verify-args *flags:
    #!/usr/bin/env bash
    set -euo pipefail

    TARGET_TRIPLET=""
    BUILD_TYPE=""
    PROFILE=""
    HAS_NOSTD="false"
    EXTRA_ARGS=""

    set -- {{ flags }}
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --)         shift; EXTRA_ARGS="$*";            break ;;
            --target)   TARGET_TRIPLET="$2";               shift 2 ;;
            --target=*) TARGET_TRIPLET="${1#--target=}";   shift ;;
            --release)  BUILD_TYPE="--release";            shift ;;
            --profile)  PROFILE="$2";                      shift 2 ;;
            --no_std)   HAS_NOSTD="true";                  shift ;;
            *)          echo "Invalid argument '$1'! Try 'just verify --help' for options." >&2; exit 1 ;;
        esac
    done

    if [[ -n "$BUILD_TYPE" && -n "$PROFILE" ]]; then
        echo "Error: --release and --profile cannot be used together." >&2
        exit 1
    fi

    if [[ -n "$BUILD_TYPE" ]]; then
        PROFILE="release"
    elif [[ -z "$PROFILE" ]]; then
        PROFILE="dev"
    fi

    echo "TARGET_TRIPLET='$TARGET_TRIPLET'"
    echo "PROFILE='$PROFILE'"
    echo "HAS_NOSTD='$HAS_NOSTD'"
    echo "EXTRA_ARGS='$EXTRA_ARGS'"

[no-exit-message]
[private]
_verify-dispatch what tool *flags:
    #!/usr/bin/env bash
    set -euo pipefail

    show_help() {
        echo "Usage: just verify <what> <tool> [flags]"
        echo ""
        echo "Scope:"
        echo "  sdk                    target the main workspace"
        echo "  integrations-zenoh     target the zenoh workspace"
        echo "  integrations-ros2-protocol  target the ros2-protocol workspace"
        echo "  integrations-ros2      target the ros2 workspace (requires a sourced ROS 2 env)"
        echo "  all                    target all workspaces"
        echo "  <package>              target a specific package (std-propagation only)"
        echo ""
        echo "Tools:"
        echo "  clippy                 run cargo clippy"
        echo "  miri                   run cargo miri on allowlisted crates"
        echo "  loom                   run Loom tests on allowlisted crates"
        echo "  kani                   run Kani proofs on allowlisted crates"
        echo "  std-propagation        verify std feature propagation"
        echo ""
        echo "Flags (clippy):"
        echo "  --target <triplet>     cross-compile for target"
        echo "  --release              build in release mode (default: debug)"
        echo "                         note: cannot be used in combination with --profile <profile>"
        echo "  --profile <profile>    build with the specified cargo profile"
        echo "                         note: cannot be used in combination with --release"
        echo "  --no_std               run with --no-default-features (sdk only)"
    }

    PARSED_ARGS=$(just _parse-verify-args {{ flags }}) || exit $?
    eval "$PARSED_ARGS"

    case "{{ what }}" in
        "")
            show_help
            exit 1
            ;;
        -*|+*)
            echo "Invalid argument '{{ what }}'!"
            echo ""
            show_help
            exit 1
            ;;
        --help|-h)
            show_help
            exit 0
            ;;
        *)
            ;;
    esac

    case "{{ tool }}" in
        clippy)          just _verify-clippy "{{ what }}" "$TARGET_TRIPLET" "$PROFILE" "$HAS_NOSTD" "$EXTRA_ARGS" ;;
        miri)            just _verify-miri "{{ what }}" "$EXTRA_ARGS" ;;
        loom)            just _verify-loom "{{ what }}" "$EXTRA_ARGS" ;;
        kani)            just _verify-kani "{{ what }}" "$EXTRA_ARGS" ;;
        std-propagation) just _verify-std-propagation "{{ what }}" ;;
        *)
            echo "Error: unknown tool '{{ tool }}' (expected: clippy|miri|loom|kani|std-propagation)" >&2
            exit 1
            ;;
    esac

# -----------------------------------------------------------------------------
# Clippy
# -----------------------------------------------------------------------------

[no-exit-message]
[private]
_verify-clippy workspace target_triplet profile has_nostd extra_args:
    #!/usr/bin/env bash
    set -eo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")

    for WS in $WORKSPACES; do
        if [ "$WS" != "sdk" ] && [ "{{ has_nostd }}" = "true" ]; then
            echo "Error: the $WS workspace cannot be built with --no_std" >&2
            exit 1
        fi

        TARGET_DIR_ARG=""
        if [ "$WS" = "integrations-ros2" ]; then
            just _ros2-require-sourced
            # Message crates built from source take precedence over the distribution's.
            if [ -f "{{ INTEGRATIONS_ROS2_MESSAGES_INSTALL_BASE }}/setup.bash" ]; then
                source "{{ INTEGRATIONS_ROS2_MESSAGES_INSTALL_BASE }}/setup.bash"
            fi
            TARGET_DIR_ARG="--target-dir {{ INTEGRATIONS_ROS2_CARGO_TARGET_DIR }}"
        fi

        MANIFEST_ARG=$(just _workspace-manifest-arg "$WS")

        TARGET_ARG=""
        if [ -n "{{ target_triplet }}" ]; then
            TARGET_ARG="--target {{ target_triplet }}"
        fi

        # TODO: Only run on subset of crates included in the no_std deployment
        if [ "{{ has_nostd }}" = "true" ]; then
            echo "Running clippy for '$WS' (no_std {{ profile }})..."
            cargo clippy --no-deps --workspace --all-targets --profile {{ profile }} \
                --no-default-features \
                --exclude iceoryx2-ffi-c \
                --exclude iceoryx2-cli \
                $TARGET_ARG \
                {{ extra_args }} \
                -- -D warnings
        else
            echo "Running clippy for '$WS' (std {{ profile }})..."
            cargo clippy --no-deps --workspace --all-targets $MANIFEST_ARG $TARGET_DIR_ARG --profile {{ profile }} $TARGET_ARG {{ extra_args }} -- -D warnings
        fi
    done

# -----------------------------------------------------------------------------
# Miri
# -----------------------------------------------------------------------------

# Crates whitelisted for which `cargo miri test` should be run.
#
# Whitelisted crates are provided in the form `<path>[:<test filter>]`,
# with the path being relative to the repository root.
MIRI_WHITELIST_SDK := "iceoryx2-link/backend:uninitialized_memory_tests iceoryx2-bb/container:panic_in_elements_drop_does_not_cause_double_free"
MIRI_WHITELIST_INTEGRATIONS_ZENOH := ""
MIRI_WHITELIST_INTEGRATIONS_ROS2_PROTOCOL := ""
MIRI_WHITELIST_INTEGRATIONS_ROS2 := ""

[private]
_verify-miri workspace extra_args:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")

    DID_RUN=false

    for WS in $WORKSPACES; do
        case "$WS" in
            sdk)                WHITELIST="{{ MIRI_WHITELIST_SDK }}" ;;
            integrations-zenoh) WHITELIST="{{ MIRI_WHITELIST_INTEGRATIONS_ZENOH }}" ;;
            integrations-ros2-protocol) WHITELIST="{{ MIRI_WHITELIST_INTEGRATIONS_ROS2_PROTOCOL }}" ;;
            integrations-ros2)  WHITELIST="{{ MIRI_WHITELIST_INTEGRATIONS_ROS2 }}" ;;
        esac

        for ENTRY in $WHITELIST; do
            CRATE="${ENTRY%%:*}"
            FILTER="${ENTRY#"$CRATE"}"
            FILTER="${FILTER#:}"
            echo "Running cargo +nightly miri test under: $CRATE ${FILTER:+(filter: $FILTER)}"
            (cd "{{ justfile_directory() }}/$CRATE" && cargo +nightly miri test {{ extra_args }} $FILTER)
            DID_RUN=true
        done
    done

    if [ "$DID_RUN" = false ]; then
        echo "No whitelisted crates for workspace '{{ workspace }}'; nothing to run."
    fi

# -----------------------------------------------------------------------------
# Loom
# -----------------------------------------------------------------------------

LOOM_CRATES_SDK := "iceoryx2-bb-lock-free"

[private]
_verify-loom workspace extra_args:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")
    DID_RUN=false

    # Cargo gives encoded flags precedence over RUSTFLAGS, even when empty.
    if [ "${CARGO_ENCODED_RUSTFLAGS+x}" = x ]; then
        FLAG_SEPARATOR=$'\x1f'
        export CARGO_ENCODED_RUSTFLAGS="${CARGO_ENCODED_RUSTFLAGS:+$CARGO_ENCODED_RUSTFLAGS$FLAG_SEPARATOR}--cfg${FLAG_SEPARATOR}loom"
    else
        export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg loom"
    fi

    for WS in $WORKSPACES; do
        case "$WS" in
            sdk) CRATES="{{ LOOM_CRATES_SDK }}" ;;
            *) continue ;;
        esac

        for CRATE in $CRATES; do
            echo "Running Loom tests for $CRATE"
            cargo test --package "$CRATE" --release --tests {{ extra_args }}
            DID_RUN=true
        done
    done

    if [ "$DID_RUN" = false ]; then
        echo "No Loom test crates for workspace '{{ workspace }}'; nothing to run."
    fi

# -----------------------------------------------------------------------------
# Kani
# -----------------------------------------------------------------------------

KANI_CRATES_SDK := "iceoryx2-bb-elementary iceoryx2-cal"

[private]
_verify-kani workspace extra_args:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")
    if [[ " $WORKSPACES " != *" sdk "* ]]; then
        echo "No Kani proof crates for workspace '{{ workspace }}'; nothing to run."
        exit 0
    fi

    for CRATE in {{ KANI_CRATES_SDK }}; do
        echo "Running Kani proofs for $CRATE"
        cargo kani --package "$CRATE" {{ extra_args }}
    done

# -----------------------------------------------------------------------------
# Std propagation
# -----------------------------------------------------------------------------

VERIFY_STD_PROPAGATION_SCRIPT := justfile_directory() / "internal/scripts/rust/verify_std_propagation.rs"

[private]
_verify-std-propagation what:
    #!/usr/bin/env bash
    set -euo pipefail

    case "{{ what }}" in
        sdk|integrations-zenoh|integrations-ros2-protocol|integrations-ros2|all) just _verify-std-propagation-workspace "{{ what }}" ;;
        *)                  just _verify-std-propagation-package "{{ what }}" ;;
    esac

[no-exit-message]
[private]
_verify-std-propagation-workspace workspace:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")

    for WS in $WORKSPACES; do
        case "$WS" in
            sdk)
                TOMLS=$(find . -name "Cargo.toml" \
                    -not -path "./target/*" \
                    -not -path "./.git/*" \
                    -not -path "./integrations/*" \
                    | grep -v "^\./Cargo\.toml$" \
                    | sort)
                ;;
            integrations-zenoh)
                TOMLS=$(find ./integrations/zenoh -name "Cargo.toml" \
                    -not -path "*/target/*" \
                    | grep -v "^\./integrations/zenoh/Cargo\.toml$" \
                    | sort)
                ;;
            integrations-ros2-protocol)
                TOMLS=$(find ./integrations/ros2-protocol -name "Cargo.toml" \
                    -not -path "*/target/*" \
                    | grep -v "^\./integrations/ros2-protocol/Cargo\.toml$" \
                    | sort)
                ;;
            integrations-ros2)
                TOMLS=$(find ./integrations/ros2 -name "Cargo.toml" \
                    -not -path "*/target/*" \
                    -not -path "./integrations/ros2/colcon/*" \
                    | grep -v "^\./integrations/ros2/Cargo\.toml$" \
                    | sort)
                ;;
        esac

        TOTAL=$(echo "$TOMLS" | wc -l)
        COUNT=0
        FAILED=0

        echo "Verifying std propagation for '$WS' ($TOTAL crates)..."

        for TOML in $TOMLS; do
            COUNT=$((COUNT + 1))
            OUTPUT=$(rust-script {{ VERIFY_STD_PROPAGATION_SCRIPT }} "$TOML" 2>&1) || {
                FAILED=$((FAILED + 1))
                echo "[$COUNT/$TOTAL] FAILED: $TOML"
                echo "$OUTPUT" | sed 's/^/   /'
                echo ""
            }
        done

        if [ $FAILED -eq 0 ]; then
            echo "All $TOTAL checks passed for '$WS'."
        else
            echo "$FAILED/$TOTAL checks failed for '$WS'."
            exit 1
        fi
    done

[private]
_verify-std-propagation-package package:
    #!/usr/bin/env bash
    set -euo pipefail

    if [[ -f "{{ package }}" ]]; then
        rust-script {{ VERIFY_STD_PROPAGATION_SCRIPT }} "{{ package }}"
    elif [[ -d "{{ package }}" ]]; then
        rust-script {{ VERIFY_STD_PROPAGATION_SCRIPT }} "{{ package }}/Cargo.toml"
    else
        MANIFEST=$(just _find-crate-manifest "{{ package }}")
        rust-script {{ VERIFY_STD_PROPAGATION_SCRIPT }} "$MANIFEST"
    fi
