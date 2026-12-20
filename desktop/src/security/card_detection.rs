use super::*;

#[path = "card_probe.rs"]
mod card;
#[path = "card_hardware.rs"]
mod card_hardware;
#[path = "card_parser.rs"]
mod card_parser;
#[path = "card_history.rs"]
mod history;
#[path = "card_presence.rs"]
mod presence;
#[path = "card_probes.rs"]
mod probes;
#[path = "card_types.rs"]
mod types;
#[path = "yubikey_usb_presence.rs"]
mod usb_presence;
#[path = "card_watchers.rs"]
mod watchers;
#[path = "yubikey_hardware.rs"]
mod yubikey_hardware;
#[path = "yubikey_types.rs"]
mod yubikey_types;

pub(super) use card::check_card_status;
pub(super) use card_hardware::is_ccid_usb_device;
pub(super) use card_parser::{parse_card_status, safe_card_text};
pub(super) use types::*;
pub(super) use usb_presence::{
    USB_PRESENCE_SCAN_INTERVAL, connected_yubikey_usb_paths, update_yubikey_usb_presence,
};
pub(super) use yubikey_hardware::{
    query_yubikey_info, usb_reader_for_yubikey, yubikey_product_image,
};
pub(super) use yubikey_types::*;
#[cfg(test)]
mod card_detection_tests {
    use super::*;

    #[test]
    fn multiple_card_records_are_not_merged() {
        let output = "Reader:First:\nversion:0304:\nvendor:0006:Yubico:\npinretry:3:0:3:\nReader:Second:\nversion:0200:\nvendor:1234:Other:\nsigcount:999:\n";
        let ParsedCardStatus::Detected(details) = parse_card_status(output) else {
            panic!("expected first card details");
        };
        assert_eq!(details.reader.as_deref(), Some("First"));
        assert_eq!(details.manufacturer.as_deref(), Some("Yubico"));
        assert_eq!(details.pin_retries, Some([3, 0, 3]));
        assert_eq!(details.signature_count, None);
    }

    #[cfg(unix)]
    #[test]
    fn status_query_detects_generic_openpgp_card_and_classifies_status_codes() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let executable = root.path().join("gpg");
        let fixture = |body: &str| {
            fs::write(&executable, format!("#!/usr/bin/python3\nimport sys\nassert sys.argv[-2:] == ['--card-status', 'all']\n{body}\n")).unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        };
        fixture(
            "print('Reader:Fixture:\\napplication type: OpenPGP\\nversion:0304:\\nvendor:0000:Generic Card Co:')",
        );
        let result = check_card_status(&executable, 0);
        assert_eq!(result.connection, CardConnection::Connected);
        let details = result.details.unwrap();
        assert_eq!(details.reader.as_deref(), Some("Fixture"));
        assert_eq!(details.application, "OpenPGP");
        assert_eq!(details.manufacturer.as_deref(), Some("Generic Card Co"));
        fixture("sys.exit(0)");
        let result = check_card_status(&executable, 0);
        assert_eq!(result.connection, CardConnection::NotDetected);
        assert!(result.details.is_none());
        fixture("print('[GNUPG:] CARDCTRL 3', file=sys.stderr); sys.exit(0)");
        let result = check_card_status(&executable, 0);
        assert_eq!(result.connection, CardConnection::Connected);
        assert!(result.details.is_none());
        fixture("print('[GNUPG:] CARDCTRL 4', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture("print('[GNUPG:] CARDCTRL 5', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::NoReader
        );
        fixture("print('[GNUPG:] CARDCTRL 6', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture(
            "print('[GNUPG:] CARDCTRL 3', file=sys.stderr); print('[GNUPG:] CARDCTRL 5', file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture(
            "print('[GNUPG:] CARDCTRL 5', file=sys.stderr); print('[GNUPG:] CARDCTRL 3', file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture(
            "print('gpg: selecting card failed: No such device', file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::NotDetected
        );
        fixture("print('gpg: OpenPGP card is locked', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Busy
        );
        fixture("print('gpg: No reader found', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::NoReader
        );
        fixture(
            "print(\"gpg: can't connect to the agent: IPC connect call failed\", file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture("sys.stderr.write('x'*100000); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
    }

    fn usb_event(action: &str, vendor: &str, interfaces: &str) -> Vec<String> {
        vec![
            format!("ACTION={action}"),
            "SUBSYSTEM=usb".into(),
            "DEVTYPE=usb_device".into(),
            "DEVPATH=/devices/pci0000:00/usb3/3-2".into(),
            format!("ID_VENDOR_ID={vendor}"),
            format!("ID_USB_INTERFACES={interfaces}"),
        ]
    }

    #[test]
    fn udev_detects_insert_remove_and_reinsert() {
        let mut devices = HashSet::new();
        let inserted = usb_event("add", "1050", ":030101:0b0000:");
        // Removal events need not include vendor/interface metadata.
        let removed = usb_event("remove", "", "");
        for event in [&inserted, &removed, &inserted] {
            let expected = event != &removed;
            assert_eq!(
                update_yubikey_usb_presence(event, &mut devices),
                Some(expected)
            );
            assert_eq!(devices.len(), usize::from(expected));
        }
    }

    #[test]
    fn udev_ignores_duplicates_and_unrelated_devices() {
        let mut devices = HashSet::new();
        assert_eq!(
            update_yubikey_usb_presence(&usb_event("add", "1234", ":0b0000:"), &mut devices),
            None
        );
        assert_eq!(
            update_yubikey_usb_presence(&usb_event("add", "1050", ":030101:"), &mut devices),
            None
        );
        let inserted = usb_event("add", "1050", ":0b0000:");
        assert_eq!(
            update_yubikey_usb_presence(&inserted, &mut devices),
            Some(true)
        );
        assert_eq!(update_yubikey_usb_presence(&inserted, &mut devices), None);
        let removed = usb_event("remove", "", "");
        assert_eq!(
            update_yubikey_usb_presence(&removed, &mut devices),
            Some(false)
        );
        assert_eq!(update_yubikey_usb_presence(&removed, &mut devices), None);
    }
}
