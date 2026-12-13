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
# Publish Recipes
# =============================================================================

SDK_CRATES_TO_PUBLISH := `echo \
    iceoryx2-pal-configuration          \
    iceoryx2-pal-concurrency-sync       \
    iceoryx2-pal-posix                  \
    iceoryx2-pal-print                  \
    iceoryx2-pal-testing                \
    iceoryx2-pal-os-api                 \
    iceoryx2-log-types                  \
    iceoryx2-log                        \
    iceoryx2-bb-print                   \
    iceoryx2-bb-elementary-traits       \
    iceoryx2-bb-loggers                 \
    iceoryx2-bb-testing                 \
    iceoryx2-bb-concurrency             \
    iceoryx2-bb-testing-macros          \
    iceoryx2-bb-elementary              \
    iceoryx2-bb-derive-macros           \
    iceoryx2-bb-si-units                \
    iceoryx2-bb-container               \
    iceoryx2-bb-system-types            \
    iceoryx2-bb-posix                   \
    iceoryx2-bb-flatbuffers-generated-reflection    \
    iceoryx2-bb-flatbuffers-generated-support-files \
    iceoryx2-bb-flatbuffers             \
    iceoryx2-bb-linux                   \
    iceoryx2-bb-lock-free               \
    iceoryx2-bb-threadsafe              \
    iceoryx2-bb-memory                  \
    iceoryx2-cal                        \
    iceoryx2-cal-conformance-tests      \
    iceoryx2                            \
    iceoryx2-testing                    \
    iceoryx2-conformance-tests          \
    iceoryx2-services-discovery         \
    iceoryx2-link-backend               \
    iceoryx2-link-carrier               \
    iceoryx2-link-adapter               \
    iceoryx2-link                       \
    iceoryx2-link-tunnel                \
    iceoryx2-link-gateway               \
    iceoryx2-link-conformance-tests     \
    iceoryx2-userland-record-and-replay \
    iceoryx2-cli`

SDK_CRATES_TO_IGNORE := `echo \
    benchmark-event                                 \
    benchmark-publish-subscribe                     \
    benchmark-publish-subscribe-flatbuffer          \
    benchmark-request-response                      \
    benchmark-queue                                 \
    component-tests_rust                            \
    example                                         \
    example-custom-service                          \
    iceoryx2-ffi-c                                  \
    iceoryx2-ffi-macros                             \
    iceoryx2-ffi-python                             \
    iceoryx2-ffi-service-types                      \
    iceoryx2-link-testing                           \
    iceoryx2-link-host-to-host-tests                \
    iceoryx2-link-conformance-tests-common          \
    iceoryx2-link-conformance-tests-nostd           \
    iceoryx2-bb-trait-tests                         \
    iceoryx2-bb-elementary-tests-common             \
    iceoryx2-bb-elementary-tests-nostd              \
    iceoryx2-bb-elementary-traits-tests-common      \
    iceoryx2-bb-elementary-traits-tests-nostd       \
    iceoryx2-bb-threadsafe-tests-common             \
    iceoryx2-bb-threadsafe-tests-nostd              \
    iceoryx2-bb-concurrency-tests-common            \
    iceoryx2-bb-concurrency-tests-nostd             \
    iceoryx2-bb-linux-tests-common                  \
    iceoryx2-bb-linux-tests-nostd                   \
    iceoryx2-bb-lock-free-tests-common              \
    iceoryx2-bb-lock-free-tests-nostd               \
    iceoryx2-bb-memory-tests-common                 \
    iceoryx2-bb-memory-tests-nostd                  \
    iceoryx2-bb-container-tests-common              \
    iceoryx2-bb-container-tests-nostd               \
    iceoryx2-bb-derive-macros-tests-common          \
    iceoryx2-bb-derive-macros-tests-nostd           \
    iceoryx2-bb-trait-tests-common                  \
    iceoryx2-bb-trait-tests-nostd                   \
    iceoryx2-bb-system-types-tests-common           \
    iceoryx2-bb-system-types-tests-nostd            \
    iceoryx2-bb-si-units-tests-common               \
    iceoryx2-bb-si-units-tests-nostd                \
    iceoryx2-bb-posix-tests-common                  \
    iceoryx2-bb-posix-tests-nostd                   \
    iceoryx2-bb-flatbuffers-tests-common            \
    iceoryx2-bb-flatbuffers-tests-nostd             \
    iceoryx2-cal-conformance-tests-common           \
    iceoryx2-cal-conformance-tests-nostd            \
    iceoryx2-cal-tests-common                       \
    iceoryx2-cal-tests-nostd                        \
    iceoryx2-conformance-tests-common               \
    iceoryx2-conformance-tests-nostd                \
    iceoryx2-tests-common                           \
    iceoryx2-tests-nostd`

INTEGRATIONS_ZENOH_CRATES_TO_PUBLISH := `echo \
    iceoryx2-integrations-zenoh-link-carrier    \
    iceoryx2-integrations-zenoh-link-tunnel-cli`

INTEGRATIONS_ZENOH_CRATES_TO_IGNORE := `echo \
    iceoryx2                        \
    iceoryx2-bb-concurrency         \
    iceoryx2-bb-elementary          \
    iceoryx2-bb-posix               \
    iceoryx2-bb-testing             \
    iceoryx2-bb-testing-macros      \
    iceoryx2-cal                    \
    iceoryx2-cli                    \
    iceoryx2-log                    \
    iceoryx2-link                   \
    iceoryx2-link-backend           \
    iceoryx2-link-carrier           \
    iceoryx2-link-conformance-tests \
    iceoryx2-link-tunnel`

INTEGRATIONS_ROS2_CRATES_TO_PUBLISH := ""

INTEGRATIONS_ROS2_CRATES_TO_IGNORE := `echo \
    iceoryx2                                    \
    iceoryx2-bb-concurrency                     \
    iceoryx2-bb-testing                         \
    iceoryx2-bb-testing-macros                  \
    iceoryx2-cli                                \
    iceoryx2-integrations-ros2-interop          \
    iceoryx2-integrations-ros2-link-adapter     \
    iceoryx2-integrations-ros2-link-gateway-cli \
    iceoryx2-link                               \
    iceoryx2-link-adapter                       \
    iceoryx2-link-backend                       \
    iceoryx2-link-conformance-tests             \
    iceoryx2-link-gateway                       \
    iceoryx2-log`

[private]
[no-exit-message]
_publish-dispatch workspace *flags:
    #!/usr/bin/env bash
    set -euo pipefail

    DRY_RUN="false"
    ALLOW_DIRTY="false"
    SANITY_CHECKS="false"
    LIST="false"
    NO_VERIFY="false"
    CHECK_OWNER="false"
    OWNER_TO_CHECK=""
    REGISTRY=""

    set -- {{ flags }}
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --dry-run)       DRY_RUN="true";            shift ;;
            --allow-dirty)   ALLOW_DIRTY="true";        shift ;;
            --sanity-checks) SANITY_CHECKS="true";      shift ;;
            --list)          LIST="true";               shift ;;
            --no-verify)     NO_VERIFY="true";          shift ;;
            --check-owner)   CHECK_OWNER="true"; OWNER_TO_CHECK="$2";   shift 2;;
            --registry)      REGISTRY="$2";             shift 2 ;;
            *)               echo "Unknown flag: $1";   exit 1 ;;
        esac
    done

    if [ -z "{{ workspace }}" ]; then
        echo "Usage: just publish <workspace> [flags]"
        echo ""
        echo "Workspace:"
        echo "  sdk             publish the main workspace crates"
        echo "  integrations-zenoh  publish the zenoh workspace crates"
        echo "  integrations-ros2   publish the ros2 workspace crates (requires a sourced ROS 2 env)"
        echo "  all             publish all workspaces in order"
        echo ""
        echo "Flags:"
        echo "  --dry-run               simulate publishing (requires Rust >= 1.90)"
        echo "  --allow-dirty           allow dirty working directory"
        echo "  --sanity-checks         run sanity checks only"
        echo "  --list                  list crates to publish"
        echo "  --no-verify             skip build verification during publishing"
        echo "  --check-owner <name>    check if user name is owner on all crates to publish"
        echo "  --registry <name>       publish to a custom registry configured in ~/.cargo/config.toml"
        exit 1
    fi

    if [ "$LIST" = "true" ]; then
        just _publish-list "{{ workspace }}"
    elif [ "$SANITY_CHECKS" = "true" ]; then
        just _publish-sanity-checks "{{ workspace }}"
    elif [ "$CHECK_OWNER" = "true" ]; then
        just _publish-check-owner "{{ workspace }}" "$OWNER_TO_CHECK"
    else
        just _publish "{{ workspace }}" "$DRY_RUN" "$ALLOW_DIRTY" "$NO_VERIFY" "$REGISTRY"
    fi

# -----------------------------------------------------------------------------
# Helpers
# -----------------------------------------------------------------------------

[private]
_publish-crates-to-publish workspace:
    #!/usr/bin/env bash
    case "{{ workspace }}" in
        sdk)                echo "{{ SDK_CRATES_TO_PUBLISH }}" ;;
        integrations-zenoh) echo "{{ INTEGRATIONS_ZENOH_CRATES_TO_PUBLISH }}" ;;
        integrations-ros2)  echo "{{ INTEGRATIONS_ROS2_CRATES_TO_PUBLISH }}" ;;
    esac

[private]
_publish-crates-to-ignore workspace:
    #!/usr/bin/env bash
    case "{{ workspace }}" in
        sdk)                echo "{{ SDK_CRATES_TO_IGNORE }}" ;;
        integrations-zenoh) echo "{{ INTEGRATIONS_ZENOH_CRATES_TO_IGNORE }}" ;;
        integrations-ros2)  echo "{{ INTEGRATIONS_ROS2_CRATES_TO_IGNORE }}" ;;
    esac

# -----------------------------------------------------------------------------
# List
# -----------------------------------------------------------------------------

[private]
_publish-list workspace:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")

    for WS in $WORKSPACES; do
        PUBLISH=$(just _publish-crates-to-publish "$WS")

        echo "Crates to publish ($WS):"
        for CRATE in $PUBLISH; do
            echo "  $CRATE"
        done
    done

# -----------------------------------------------------------------------------
# Sanity checks
# -----------------------------------------------------------------------------

[private]
_publish-sanity-checks workspace:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")

    for WS in $WORKSPACES; do
        echo "Running sanity checks for '$WS'..."
        just _publish-check-completeness "$WS"
        just _publish-check-cyclic-deps "$WS"
        echo "All sanity checks passed."
    done

[private]
[no-exit-message]
_publish-check-completeness workspace:
    #!/usr/bin/env bash
    set -euo pipefail

    MANIFEST_FLAG=$(just _workspace-manifest-arg "{{ workspace }}")

    WORKSPACE_CRATES=$(cargo tree --workspace --depth 1 --prefix none $MANIFEST_FLAG \
        | grep -v '(\*)' \
        | grep -E '^(iceoryx2|benchmark|example)' \
        | awk '{print $1}' \
        | sort | uniq)

    PUBLISH=$(just _publish-crates-to-publish "{{ workspace }}")
    IGNORE=$(just _publish-crates-to-ignore "{{ workspace }}")

    HAS_ERROR=false
    for CRATE in $WORKSPACE_CRATES; do
        if [[ -n "$IGNORE" ]] && [[ " $IGNORE " =~ " ${CRATE} " ]]; then
            continue
        fi
        if [[ " $PUBLISH " =~ " ${CRATE} " ]]; then
            continue
        fi
        echo "ERROR: Crate '$CRATE' is neither in the publish nor ignore list for '{{ workspace }}'."
        HAS_ERROR=true
    done

    if [ "$HAS_ERROR" = true ]; then
        exit 1
    fi

[private]
[no-exit-message]
_publish-check-cyclic-deps workspace:
    #!/usr/bin/env bash
    set -euo pipefail

    MANIFEST_FLAG=$(just _workspace-manifest-arg "{{ workspace }}")
    PUBLISH=$(just _publish-crates-to-publish "{{ workspace }}")

    ALLOWED=""
    HAS_ERROR=false

    for CRATE in $PUBLISH; do
        ALLOWED="$ALLOWED $CRATE"

        DEPS=$(cargo tree --package "$CRATE" --depth 1 --prefix none --edges normal $MANIFEST_FLAG \
            | grep -v '(\*)' \
            | grep -e '^iceoryx2' \
            | awk '{print $1}' \
            | sort | uniq)

        for DEP in $DEPS; do
            if [[ ! " $PUBLISH " =~ " ${DEP} " ]]; then
                # Dependency is not in this workspace's publish list (e.g. SDK crate)
                continue
            fi
            if [[ " $ALLOWED " =~ " ${DEP} " ]]; then
                continue
            fi
            echo "ERROR: '$CRATE' dependency '$DEP' is out of order for publishing!"
            HAS_ERROR=true
        done
    done

    if [ "$HAS_ERROR" = true ]; then
        exit 1
    fi


[private]
[no-exit-message]
_publish-check-owner workspace owner_to_check:
    #!/usr/bin/env bash
    set -euo pipefail

    if [ "{{ owner_to_check }}" = "" ]; then
        echo "no owner to check provided"
        exit 1
    fi

    FOUND_CRATES=()
    NOT_FOUND_CRATES=()
    NOT_PUBLISHED_CRATES=()

    CRATES_TO_PUBLISH=$(just _publish-crates-to-publish "{{ workspace }}")

    for CRATE in $CRATES_TO_PUBLISH; do
        printf '\r\x1b[K  Processing %s' "$CRATE"

        if OWNERS=$(cargo owner --quiet --list "$CRATE" 2>/dev/null); then
            OWNER_FOUND=""
            while read -r OWNER REST; do
                if [ "$OWNER" = "{{ owner_to_check }}" ]; then
                    OWNER_FOUND="$OWNER"
                    break
                fi
            done <<< "$OWNERS"

            if [ "$OWNER_FOUND" = "" ]; then
                NOT_FOUND_CRATES+=("$CRATE")
            else
                FOUND_CRATES+=("$CRATE")
            fi
        else
            EXIT_CODE=$?
            if [ "$EXIT_CODE" -eq 101 ]; then
                NOT_PUBLISHED_CRATES+=("$CRATE")
            else
                echo "$CRATE -> unexpected error ($EXIT_CODE)" >&2
                exit 1
            fi
        fi
    done
    # remove the "Processing ..." printing
    printf '\r\x1b[K'

    echo ""
    echo "=== Summary {{ workspace }} ==="
    echo ""

    echo "{{ owner_to_check }} is owner of ${#FOUND_CRATES[@]} crates:"
    if [ "${#FOUND_CRATES[@]}" -gt 0 ]; then
        printf '  - %s\n' "${FOUND_CRATES[@]}"
    else
        echo "  (none)"
    fi

    echo ""
    echo "{{ owner_to_check }} is not owner of ${#NOT_FOUND_CRATES[@]} crates:"
    if [ "${#NOT_FOUND_CRATES[@]}" -gt 0 ]; then
        printf '  - %s\n' "${NOT_FOUND_CRATES[@]}"
    else
        echo "  (none)"
    fi

    echo ""
    echo "${#NOT_PUBLISHED_CRATES[@]} crates are not yet published and have no owner:"
    if [ "${#NOT_PUBLISHED_CRATES[@]}" -gt 0 ]; then
        printf '  - %s\n' "${NOT_PUBLISHED_CRATES[@]}"
    else
        echo "  (none)"
    fi

# -----------------------------------------------------------------------------
# Publish
# -----------------------------------------------------------------------------

[private]
_publish workspace dry_run allow_dirty no_verify registry:
    #!/usr/bin/env bash
    set -euo pipefail

    WORKSPACES=$(just _parse-workspace "{{ workspace }}")

    for WS in $WORKSPACES; do
        if [ "{{ workspace }}" = "all" ]; then
            echo "=== $WS ==="
        fi

        just _publish-sanity-checks "$WS"

        if [ "{{ dry_run }}" = "true" ]; then
            just _publish-dry-run "$WS" "{{ allow_dirty }}" "{{ no_verify }}" "{{ registry }}"
        else
            just _publish-run "$WS" "{{ allow_dirty }}" "{{ no_verify }}" "{{ registry }}"
        fi

        if [ "{{ workspace }}" = "all" ]; then
            echo ""
        fi
    done

[private]
_publish-exclude-args workspace:
    #!/usr/bin/env bash
    set -euo pipefail

    MANIFEST_FLAG=$(just _workspace-manifest-arg "{{ workspace }}")
    IGNORE=$(just _publish-crates-to-ignore "{{ workspace }}")

    MEMBERS=$(cargo metadata --format-version=1 --no-deps $MANIFEST_FLAG \
        | jq -r '.packages[].name')

    EXCLUDE_ARGS=""
    for CRATE in $IGNORE; do
        if echo "$MEMBERS" | grep -qx "$CRATE"; then
            EXCLUDE_ARGS+="--exclude $CRATE "
        fi
    done
    echo "$EXCLUDE_ARGS"

[private]
_publish-dry-run workspace allow_dirty no_verify registry:
    #!/usr/bin/env bash
    set -euo pipefail

    MANIFEST_FLAG=$(just _workspace-manifest-arg "{{ workspace }}")
    EXCLUDE_ARGS=$(just _publish-exclude-args "{{ workspace }}")

    DIRTY_FLAG=""
    if [ "{{ allow_dirty }}" = "true" ]; then
        DIRTY_FLAG="--allow-dirty"
    fi

    NO_VERIFY_FLAG=""
    if [ "{{ no_verify }}" = "true" ]; then
        NO_VERIFY_FLAG="--no-verify"
    fi

    REGISTRY_FLAG=""
    if [ -n "{{ registry }}" ]; then
        REGISTRY_FLAG="--registry {{ registry }}"
    fi

    if [ -z "$(just _publish-crates-to-publish "{{ workspace }}")" ]; then
        echo "Nothing to publish in '{{ workspace }}'."
        exit 0
    fi
    echo "Publishing '{{ workspace }}' (dry-run)..."
    cargo publish --dry-run --workspace \
        $MANIFEST_FLAG $REGISTRY_FLAG $EXCLUDE_ARGS $DIRTY_FLAG $NO_VERIFY_FLAG
    echo "Done."

[private]
_publish-run workspace allow_dirty no_verify registry:
    #!/usr/bin/env bash
    set -euo pipefail

    MANIFEST_FLAG=$(just _workspace-manifest-arg "{{ workspace }}")
    EXCLUDE_ARGS=$(just _publish-exclude-args "{{ workspace }}")

    DIRTY_FLAG=""
    if [ "{{ allow_dirty }}" = "true" ]; then
        DIRTY_FLAG="--allow-dirty"
    fi

    NO_VERIFY_FLAG=""
    if [ "{{ no_verify }}" = "true" ]; then
        NO_VERIFY_FLAG="--no-verify"
    fi

    REGISTRY_FLAG=""
    if [ -n "{{ registry }}" ]; then
        REGISTRY_FLAG="--registry {{ registry }}"
    fi

    if [ -z "$(just _publish-crates-to-publish "{{ workspace }}")" ]; then
        echo "Nothing to publish in '{{ workspace }}'."
        exit 0
    fi
    echo "Publishing '{{ workspace }}'..."
    cargo publish --workspace $MANIFEST_FLAG $REGISTRY_FLAG $EXCLUDE_ARGS $DIRTY_FLAG $NO_VERIFY_FLAG
    echo "Done."
