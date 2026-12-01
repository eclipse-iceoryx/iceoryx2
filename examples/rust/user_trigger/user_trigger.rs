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

use core::time::Duration;

extern crate alloc;
use alloc::boxed::Box;
use alloc::sync::Arc;

use iceoryx2::prelude::*;
use iceoryx2_bb_concurrency::atomic::{AtomicBool, Ordering};
use iceoryx2_bb_posix::clock::nanosleep;
use iceoryx2_bb_posix::thread::{ThreadBuilder, ThreadName};

static KEEP_RUNNING: AtomicBool = AtomicBool::new(true);
const CYCLE_TIME: Duration = Duration::from_secs(1);

fn main() -> Result<(), Box<dyn core::error::Error>> {
    set_log_level_from_env_or(LogLevel::Info);

    let node = NodeBuilder::new().create::<ipc::Service>()?;
    let waitset = node.waitset_builder().create()?;

    let user_trigger = Arc::new(node.create_user_trigger()?);
    let guard = waitset.attach_notification(&*user_trigger)?;

    let in_thread_user_trigger = user_trigger.clone();
    let notifier_thread = ThreadBuilder::new()
        .name(&ThreadName::from_bytes(b"notifier").unwrap())
        .spawn(move || {
            while KEEP_RUNNING.load(Ordering::Relaxed) {
                nanosleep(CYCLE_TIME).unwrap();
                in_thread_user_trigger.notify().unwrap();
            }
        })?;

    let on_event = |attachment_id: WaitSetAttachmentId<ipc::Service>| {
        if attachment_id.has_event_from(&guard) && user_trigger.reset().unwrap() {
            coutln!("WaitSet woken up by the user trigger");
        }

        CallbackProgression::Continue
    };

    let result = waitset.wait_and_process(on_event);

    KEEP_RUNNING.store(false, Ordering::Relaxed);
    drop(notifier_thread);

    result?;

    coutln!("exit");

    Ok(())
}
