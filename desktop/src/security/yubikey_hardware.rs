use super::card_hardware::connected_ccid_usb_readers;
use super::*;

pub(crate) fn yubikey_product_image(device_type: Option<&str>) -> Option<Arc<Image>> {
    let device_type = device_type?.trim();
    [
        ("YubiKey 5Ci", &YUBIKEY_5CI_IMAGE),
        ("YubiKey 5C Nano", &YUBIKEY_5C_NANO_IMAGE),
        ("YubiKey 5 Nano", &YUBIKEY_5_NANO_IMAGE),
        ("YubiKey 5C NFC", &YUBIKEY_5C_NFC_IMAGE),
        ("YubiKey 5 NFC", &YUBIKEY_5_NFC_IMAGE),
        ("YubiKey 5C", &YUBIKEY_5C_IMAGE),
    ]
    .into_iter()
    .find(|(model, _)| device_type.eq_ignore_ascii_case(model))
    .map(|(_, image)| Arc::clone(&**image))
}

pub(crate) fn query_yubikey_info(probe_id: u64) -> YubiKeyInfo {
    // The ykman CLI enumerates PC/SC, starting pcscd on systems with socket
    // activation. pcscd can then claim CCID on replug until its idle timeout,
    // starving GnuPG's built-in driver. Restrict metadata reads to FIDO HID.
    let mut command = Command::new("python3");
    let Ok(child) = command
        .args(["-c", include_str!("yubikey_info.py")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return YubiKeyInfo::default();
    };

    trace!("probe.spawned id={probe_id} child_pid={}", child.id());
    let started = Instant::now();
    let Ok(output) = process_output::collect(child, Duration::from_secs(2)) else {
        return YubiKeyInfo::default();
    };
    trace!(
        "probe.output id={probe_id} stdout_bytes={} stderr_bytes={} elapsed_ms={}",
        output.stdout.len(),
        output.stderr.len(),
        started.elapsed().as_millis()
    );
    if !output.status.success() {
        return YubiKeyInfo::default();
    }

    let mut info = YubiKeyInfo::default();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        let value = safe_card_text(value.trim());
        if value.is_empty() {
            continue;
        }
        match label.trim().to_ascii_lowercase().as_str() {
            "device type" => info.device_type = Some(value),
            "firmware version" => info.firmware_version = Some(value),
            "form factor" => info.form_factor = Some(value),
            // Serial numbers and capability details are intentionally not retained.
            _ => {}
        }
    }
    info
}

pub(crate) fn usb_reader_for_yubikey(reader: Option<&str>) -> Option<UsbReaderDetails> {
    let mut readers = connected_ccid_usb_readers(reader);
    let mut matching = readers
        .iter()
        .filter(|(_, reader_match)| *reader_match)
        .map(|(details, _)| details)
        .collect::<Vec<_>>();
    if matching.len() == 1 {
        return matching.pop().cloned();
    }

    let mut yubico_readers = readers
        .iter()
        .filter(|(details, _)| details.vendor_id == 0x1050)
        .map(|(details, _)| details)
        .collect::<Vec<_>>();
    if yubico_readers.len() == 1 {
        return yubico_readers.pop().cloned();
    }

    if readers.len() == 1 {
        return readers.pop().map(|(details, _)| details);
    }

    None
}
