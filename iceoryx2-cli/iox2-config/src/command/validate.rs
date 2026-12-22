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

use anyhow::{Result, anyhow};
use core::time::Duration;
use iceoryx2::config::Config;
use iceoryx2_bb_posix::file::File;
use iceoryx2_bb_posix::system_configuration::GLOBAL_CONFIG_PATH;
use iceoryx2_bb_system_types::file_path::FilePath;
use iceoryx2_bb_system_types::path::Path as IoxPath;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ValidationReport {
    pub(crate) errors: Vec<String>,
}

impl ValidationReport {
    pub(crate) fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

pub(crate) fn validate_config(path: Option<PathBuf>, allow_unknown_keys: bool) -> Result<()> {
    let target_path = match path {
        Some(p) => p,
        None => match resolve_default_config_path() {
            Some(p) => p,
            None => {
                println!(
                    "No configuration file found in default search paths; built-in defaults are valid."
                );
                return Ok(());
            }
        },
    };

    let contents = std::fs::read_to_string(&target_path).map_err(|e| {
        anyhow!(
            "Failed to read configuration file '{}': {e}",
            target_path.display()
        )
    })?;

    let report = validate_toml_str(&contents, allow_unknown_keys);
    if report.is_valid() {
        println!("Configuration '{}' is valid.", target_path.display());
        Ok(())
    } else {
        let mut msg = format!(
            "Configuration '{}' failed validation with {} error(s):",
            target_path.display(),
            report.errors.len()
        );
        for err in &report.errors {
            msg.push_str(&format!("\n  - {err}"));
        }
        Err(anyhow!(msg))
    }
}

pub(crate) fn validate_toml_str(contents: &str, allow_unknown_keys: bool) -> ValidationReport {
    let mut report = ValidationReport::default();

    let raw_value: toml::Value = match toml::from_str(contents) {
        Ok(v) => v,
        Err(e) => {
            report.errors.push(format!("TOML syntax error: {e}"));
            return report;
        }
    };

    if !allow_unknown_keys {
        let schema = schema_reference_value();
        collect_unknown_keys(&raw_value, &schema, "", &mut report.errors);
    }

    match toml::from_str::<Config>(contents) {
        Ok(config) => {
            validate_semantics(&config, &mut report.errors);
        }
        Err(e) => {
            report
                .errors
                .push(format!("Configuration deserialization error: {e}"));
        }
    }

    report
}

fn schema_reference_value() -> toml::Value {
    let mut reference = Config::default();
    reference.global.service.flatbuffer_schema_path = Some(IoxPath::new_root_path());
    reference.defaults.event.deadline = Some(Duration::from_secs(1));
    reference.defaults.event.notifier_created_event = Some(0);
    reference.defaults.event.notifier_dropped_event = Some(0);
    reference.defaults.event.notifier_dead_event = Some(0);

    toml::Value::try_from(reference).expect("default Config must serialize to toml::Value")
}

fn collect_unknown_keys(
    actual: &toml::Value,
    expected: &toml::Value,
    prefix: &str,
    errors: &mut Vec<String>,
) {
    let (toml::Value::Table(actual_table), toml::Value::Table(expected_table)) = (actual, expected)
    else {
        return;
    };

    for (key, value) in actual_table {
        let full_key = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };

        match expected_table.get(key) {
            Some(expected_child) => {
                collect_unknown_keys(value, expected_child, &full_key, errors);
            }
            None => {
                errors.push(format!("Unknown configuration key '{full_key}'"));
            }
        }
    }
}

fn validate_semantics(config: &Config, errors: &mut Vec<String>) {
    let ps = &config.defaults.publish_subscribe;
    check_nonzero(
        ps.max_subscribers,
        "defaults.publish-subscribe.max-subscribers",
        errors,
    );
    check_nonzero(
        ps.max_publishers,
        "defaults.publish-subscribe.max-publishers",
        errors,
    );
    check_nonzero(ps.max_nodes, "defaults.publish-subscribe.max-nodes", errors);
    check_nonzero(
        ps.subscriber_max_buffer_size,
        "defaults.publish-subscribe.subscriber-max-buffer-size",
        errors,
    );
    check_nonzero(
        ps.subscriber_max_borrowed_samples,
        "defaults.publish-subscribe.subscriber-max-borrowed-samples",
        errors,
    );
    check_nonzero(
        ps.publisher_max_loaned_samples,
        "defaults.publish-subscribe.publisher-max-loaned-samples",
        errors,
    );

    let ev = &config.defaults.event;
    check_nonzero(ev.max_listeners, "defaults.event.max-listeners", errors);
    check_nonzero(ev.max_notifiers, "defaults.event.max-notifiers", errors);
    check_nonzero(ev.max_nodes, "defaults.event.max-nodes", errors);

    for (field, value) in [
        (
            "defaults.event.notifier-created-event",
            ev.notifier_created_event,
        ),
        (
            "defaults.event.notifier-dropped-event",
            ev.notifier_dropped_event,
        ),
        ("defaults.event.notifier-dead-event", ev.notifier_dead_event),
    ] {
        if let Some(id) = value
            && id > ev.event_id_max_value
        {
            errors.push(format!(
                "'{field}' ({id}) exceeds 'defaults.event.event-id-max-value' ({})",
                ev.event_id_max_value
            ));
        }
    }

    let rr = &config.defaults.request_response;
    check_nonzero(
        rr.max_active_requests_per_client,
        "defaults.request-response.max-active-requests-per-client",
        errors,
    );
    check_nonzero(
        rr.max_response_buffer_size,
        "defaults.request-response.max-response-buffer-size",
        errors,
    );
    check_nonzero(
        rr.max_servers,
        "defaults.request-response.max-servers",
        errors,
    );
    check_nonzero(
        rr.max_clients,
        "defaults.request-response.max-clients",
        errors,
    );
    check_nonzero(rr.max_nodes, "defaults.request-response.max-nodes", errors);
    check_nonzero(
        rr.max_borrowed_responses_per_pending_response,
        "defaults.request-response.max-borrowed-responses-per-pending-response",
        errors,
    );
    check_nonzero(
        rr.max_loaned_requests,
        "defaults.request-response.max-loaned-requests",
        errors,
    );
    check_nonzero(
        rr.server_max_loaned_responses_per_request,
        "defaults.request-response.server-max-loaned-responses-per-request",
        errors,
    );

    let bb = &config.defaults.blackboard;
    check_nonzero(bb.max_readers, "defaults.blackboard.max-readers", errors);
    check_nonzero(bb.max_nodes, "defaults.blackboard.max-nodes", errors);
}

fn check_nonzero(value: usize, key: &str, errors: &mut Vec<String>) {
    if value == 0 {
        errors.push(format!("'{key}' must be greater than 0"));
    }
}

fn resolve_default_config_path() -> Option<PathBuf> {
    let mut candidates: Vec<FilePath> = vec![Config::default_config_file_path()];

    if let Ok(user) = iceoryx2_bb_posix::user::User::from_self()
        && let Some(details) = user.details()
    {
        let mut user_dir = *details.config_dir();
        if user_dir
            .add_path_entry(&Config::relative_config_path())
            .is_ok()
            && let Ok(fp) =
                FilePath::from_path_and_file(&user_dir, &Config::default_config_file_name())
        {
            candidates.push(fp);
        }
    }

    let mut global_dir = GLOBAL_CONFIG_PATH;
    if global_dir
        .add_path_entry(&Config::relative_config_path())
        .is_ok()
        && let Ok(fp) =
            FilePath::from_path_and_file(&global_dir, &Config::default_config_file_name())
    {
        candidates.push(fp);
    }

    for candidate in candidates {
        if matches!(File::does_exist(&candidate), Ok(true)) {
            return Some(Path::new(candidate.as_str()).to_path_buf());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn default_config_is_valid() {
        let toml_str = toml::to_string_pretty(&Config::default()).unwrap();
        let report = validate_toml_str(&toml_str, false);
        assert!(report.is_valid(), "unexpected errors: {:?}", report.errors);
    }

    #[test]
    fn empty_config_uses_defaults_and_is_valid() {
        let report = validate_toml_str("", false);
        assert!(report.is_valid(), "unexpected errors: {:?}", report.errors);
    }

    #[test]
    fn optional_fields_are_accepted_in_strict_mode() {
        let toml_str = r#"
[global.service]
flatbuffer-schema-path = "/tmp"

[defaults.event]
event-id-max-value = 255
notifier-created-event = 1
notifier-dropped-event = 2
notifier-dead-event = 3

[defaults.event.deadline]
secs = 1
nanos = 0
"#;
        let report = validate_toml_str(toml_str, false);
        assert!(report.is_valid(), "unexpected errors: {:?}", report.errors);
    }

    #[test]
    fn unknown_keys_rejected_by_default_and_allowed_with_flag() {
        let toml_str = r#"
[global]
nonexistent-key = 42
"#;
        let strict_report = validate_toml_str(toml_str, false);
        assert!(!strict_report.is_valid());
        assert!(
            strict_report
                .errors
                .iter()
                .any(|e| e.contains("global.nonexistent-key"))
        );

        let relaxed_report = validate_toml_str(toml_str, true);
        assert!(
            relaxed_report.is_valid(),
            "unexpected errors: {:?}",
            relaxed_report.errors
        );
    }

    #[test]
    fn syntax_error_is_reported() {
        let report = validate_toml_str("[global\nprefix = 'iox2_'", false);
        assert!(!report.is_valid());
        assert!(report.errors[0].contains("TOML syntax error"));
    }

    #[test]
    fn semantic_zero_capacities_and_event_id_overflow_are_reported() {
        let toml_str = r#"
[defaults.publish-subscribe]
max-subscribers = 0

[defaults.event]
event-id-max-value = 10
notifier-dead-event = 11
"#;
        let report = validate_toml_str(toml_str, false);
        assert!(!report.is_valid());
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("defaults.publish-subscribe.max-subscribers"))
        );
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("defaults.event.notifier-dead-event"))
        );
    }

    #[test]
    fn validate_config_reads_file_from_disk() {
        let tmp = NamedTempFile::new().unwrap();
        let toml_str = toml::to_string_pretty(&Config::default()).unwrap();
        std::fs::write(tmp.path(), toml_str).unwrap();

        assert!(validate_config(Some(tmp.path().to_path_buf()), false).is_ok());
    }
}
