use super::*;

pub(crate) fn check_card_status(executable: &std::path::Path, probe_id: u64) -> CardProbeResult {
    trace!("probe.query id={probe_id} mode=card-status-all");
    let Ok(child) = Command::new(executable)
        .args([
            "--batch",
            "--no-tty",
            "--with-colons",
            "--status-fd=2",
            // Plain card-status only LEARNs the current session. The explicit
            // all form issues SERIALNO first, rescanning readers after replug.
            "--card-status",
            "all",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        trace!("probe.spawn_error id={probe_id} kind=gpg");
        return CardProbeResult {
            connection: CardConnection::Unavailable,
            details: None,
        };
    };

    trace!("probe.spawned id={probe_id} child_pid={}", child.id());
    let started = Instant::now();
    let output = match process_output::collect(child, Duration::from_secs(5)) {
        Ok(output) => output,
        Err(error) => {
            let connection = classify_process_error(error.kind());
            trace!(
                "probe.output_error id={probe_id} kind={:?} classification={connection:?}",
                error.kind()
            );
            return CardProbeResult {
                connection,
                details: None,
            };
        }
    };
    let empty = output.stdout.is_empty() && output.stderr.is_empty();
    let outcome = if !output.status.success() {
        "failed"
    } else if empty {
        "empty"
    } else {
        "output"
    };
    trace!(
        "probe.output id={probe_id} outcome={outcome} exit={:?} stdout_bytes={} stderr_bytes={} elapsed_ms={}",
        output.status.code(),
        output.stdout.len(),
        output.stderr.len(),
        started.elapsed().as_millis()
    );
    if empty {
        return CardProbeResult {
            connection: if output.status.success() {
                CardConnection::NotDetected
            } else {
                CardConnection::Unavailable
            },
            details: None,
        };
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined_output = format!("{stdout}\n{stderr}");
    if let ParsedCardStatus::Detected(details) = parse_card_status(&combined_output) {
        return CardProbeResult {
            connection: CardConnection::Connected,
            details: Some(details),
        };
    }
    if let Some(connection) = card_control_connection(&stderr) {
        return CardProbeResult {
            connection,
            details: None,
        };
    }
    if output.status.success() {
        return CardProbeResult {
            connection: CardConnection::NotDetected,
            details: None,
        };
    }

    // Diagnostics are consulted only to classify failures and are never retained or displayed.
    for line in stderr.lines() {
        for status in ["ERROR", "FAILURE", "SC_OP_FAILURE"] {
            if line
                .strip_prefix("[GNUPG:] ")
                .and_then(|line| line.strip_prefix(status))
                .is_some_and(|rest| rest.starts_with(' '))
            {
                let code = line
                    .split_whitespace()
                    .last()
                    .and_then(|value| value.parse::<u32>().ok());
                trace!("probe.gpg_error id={probe_id} status={status} code={code:?}");
            }
        }
    }
    let diagnostic = stderr.to_ascii_lowercase();
    let connection = if diagnostic.contains("no agent running")
        || diagnostic.contains("can't connect to the agent")
        || diagnostic.contains("cannot connect to the agent")
    {
        CardConnection::Unavailable
    } else if diagnostic.contains("busy") || diagnostic.contains("locked") {
        CardConnection::Busy
    } else if diagnostic.contains("no reader") || diagnostic.contains("reader not found") {
        CardConnection::NoReader
    } else if [
        "no such device",
        "no card",
        "card not present",
        "selecting card failed",
        "card not available",
    ]
    .iter()
    .any(|message| diagnostic.contains(message))
    {
        CardConnection::NotDetected
    } else {
        CardConnection::Unavailable
    };
    CardProbeResult {
        connection,
        details: None,
    }
}

fn classify_process_error(kind: std::io::ErrorKind) -> CardConnection {
    match kind {
        std::io::ErrorKind::TimedOut => CardConnection::Busy,
        _ => CardConnection::Unavailable,
    }
}

// GnuPG documents CARDCTRL values 3–6 in doc/DETAILS. CARDCTRL 4 is
// ambiguous in current GnuPG source: it is also emitted for generic SERIALNO
// failures, so leave it to the diagnostic fallback.
fn card_control_connection(stderr: &str) -> Option<CardConnection> {
    let mut connection: Option<CardConnection> = None;
    for line in stderr.lines() {
        let Some(record) = line.strip_prefix("[GNUPG:] CARDCTRL ") else {
            continue;
        };
        let Some(code) = record.split_whitespace().next() else {
            continue;
        };
        let status = match code {
            "3" => Some(CardConnection::Connected),
            "5" => Some(CardConnection::NoReader),
            "6" => Some(CardConnection::Unavailable),
            _ => None,
        };
        let Some(status) = status else {
            continue;
        };
        if connection.is_some_and(|known| known != status) {
            return None;
        }
        connection = Some(status);
    }
    connection
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gpg_timeouts_are_classified_as_busy() {
        assert_eq!(
            classify_process_error(std::io::ErrorKind::TimedOut),
            CardConnection::Busy
        );
        for kind in [
            std::io::ErrorKind::Other,
            std::io::ErrorKind::PermissionDenied,
            std::io::ErrorKind::Unsupported,
        ] {
            assert_eq!(classify_process_error(kind), CardConnection::Unavailable);
        }
    }
}
