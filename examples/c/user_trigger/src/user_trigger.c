// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache Software License 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
// which is available at https://opensource.org/licenses/MIT.
//
// SPDX-License-Identifier: Apache-2.0 OR MIT

#include "iox2/iceoryx2.h"

#if defined(_WIN32) || defined(WIN32) || defined(__WIN32__) || defined(_WIN64)
#include <stdio.h>

int main(void) {
    printf("This example does not run on windows\n");
    return -1;
}
#else
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdio.h>
#include <unistd.h>

struct Context {
    iox2_user_trigger_h_ref user_trigger;
    iox2_waitset_guard_h_ref guard;
    atomic_bool keep_running;
};

static void* notifier_thread(void* context) {
    struct Context* ctx = (struct Context*) context;

    while (atomic_load(&ctx->keep_running)) {
        sleep(1);
        int ret_val = iox2_user_trigger_notify(ctx->user_trigger);
        if (ret_val != IOX2_OK) {
            printf("Unable to notify the user trigger! Error: %d\n", ret_val);
            break;
        }
    }

    return NULL;
}

static iox2_callback_progression_e on_event(iox2_waitset_attachment_id_h attachment_id, void* context) {
    struct Context* ctx = (struct Context*) context;
    iox2_callback_progression_e progression = iox2_callback_progression_e_CONTINUE;

    if (iox2_waitset_attachment_id_has_event_from(&attachment_id, ctx->guard)) {
        bool was_notified = false;
        int ret_val = iox2_user_trigger_reset(ctx->user_trigger, &was_notified);
        if (ret_val != IOX2_OK) {
            printf("Unable to reset the user trigger! Error: %d\n", ret_val);
            progression = iox2_callback_progression_e_STOP;
        } else if (was_notified) {
            printf("WaitSet woken up by the user trigger\n");
        }
    }

    iox2_waitset_attachment_id_drop(attachment_id);
    return progression;
}

int main(void) {
    iox2_set_log_level_from_env_or(iox2_log_level_e_INFO);
    int ret_val = 0;

    iox2_node_builder_h node_builder_handle = iox2_node_builder_new(NULL);
    iox2_node_h node_handle = NULL;
    ret_val = iox2_node_builder_create(node_builder_handle, NULL, iox2_service_type_e_IPC, &node_handle);
    if (ret_val != IOX2_OK) {
        printf("Could not create node! Error: %d\n", ret_val);
        goto end;
    }

    iox2_waitset_builder_h waitset_builder = iox2_node_waitset_builder(&node_handle, NULL);
    iox2_waitset_h waitset = NULL;
    ret_val = iox2_waitset_builder_create(waitset_builder, NULL, &waitset);
    if (ret_val != IOX2_OK) {
        printf("Unable to create waitset! Error: %d\n", ret_val);
        goto drop_node;
    }

    iox2_user_trigger_h user_trigger = NULL;
    ret_val = iox2_node_create_user_trigger(&node_handle, NULL, &user_trigger);
    if (ret_val != IOX2_OK) {
        printf("Unable to create user trigger! Error: %d\n", ret_val);
        goto drop_waitset;
    }

    iox2_waitset_guard_h guard = NULL;
    ret_val =
        iox2_waitset_attach_notification(&waitset, iox2_user_trigger_get_file_descriptor(&user_trigger), NULL, &guard);
    if (ret_val != IOX2_OK) {
        printf("Unable to attach user trigger! Error: %d\n", ret_val);
        goto drop_user_trigger;
    }

    struct Context context;
    context.user_trigger = &user_trigger;
    context.guard = &guard;
    atomic_init(&context.keep_running, true);

    pthread_t notifier = 0;
    if (pthread_create(&notifier, NULL, notifier_thread, (void*) &context) != 0) {
        printf("Unable to start the notifier thread!\n");
        goto drop_guard;
    }

    iox2_waitset_run_result_e result = iox2_waitset_run_result_e_STOP_REQUEST;
    ret_val = iox2_waitset_wait_and_process(&waitset, on_event, (void*) &context, &result);
    if (ret_val != IOX2_OK) {
        printf("Failure in WaitSet::wait_and_process loop! Error: %d\n", ret_val);
    }

    atomic_store(&context.keep_running, false);
    pthread_join(notifier, NULL);

    printf("exit\n");

drop_guard:
    iox2_waitset_guard_drop(guard);

drop_user_trigger:
    iox2_user_trigger_drop(user_trigger);

drop_waitset:
    iox2_waitset_drop(waitset);

drop_node:
    iox2_node_drop(node_handle);

end:
    return 0;
}
#endif
