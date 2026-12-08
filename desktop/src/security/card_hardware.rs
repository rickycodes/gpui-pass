use super::*;
use crate::i18n;
use fluent_bundle::FluentArgs;

pub(super) fn connected_ccid_usb_readers(reader: Option<&str>) -> Vec<(UsbReaderDetails, bool)> {
    scan_ccid_usb_readers(std::path::Path::new("/sys"), reader)
}

fn scan_ccid_usb_readers(
    sys_root: &std::path::Path,
    reader: Option<&str>,
) -> Vec<(UsbReaderDetails, bool)> {
    let reader = normalize_usb_label(reader.unwrap_or_default());
    let Ok(devices) = std::fs::read_dir(sys_root.join("bus/usb/devices")) else {
        return Vec::new();
    };
    let mut readers = Vec::new();
    for entry in devices.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some((bus, port)) = name.split_once('-') else {
            continue;
        };
        if bus.is_empty() || port.is_empty() || !is_ccid_usb_device(&path) {
            continue;
        }

        let vendor_id = std::fs::read_to_string(path.join("idVendor"))
            .ok()
            .and_then(|value| u16::from_str_radix(value.trim(), 16).ok());
        let product_id = std::fs::read_to_string(path.join("idProduct"))
            .ok()
            .and_then(|value| u16::from_str_radix(value.trim(), 16).ok());
        let (Some(vendor_id), Some(product_id)) = (vendor_id, product_id) else {
            continue;
        };
        let product = std::fs::read_to_string(path.join("product")).unwrap_or_default();
        let product = safe_card_text(product.trim());
        let manufacturer = std::fs::read_to_string(path.join("manufacturer")).unwrap_or_default();
        let manufacturer = safe_card_text(manufacturer.trim());
        let display_name = if manufacturer.is_empty()
            || normalize_usb_label(&product).starts_with(&normalize_usb_label(&manufacturer))
        {
            product.clone()
        } else {
            format!("{manufacturer} {product}")
        };
        let normalized_product = normalize_usb_label(&product);
        let normalized_display_name = normalize_usb_label(&display_name);
        let reader_match = !reader.is_empty()
            && normalized_product.len() >= 4
            && (reader.contains(&normalized_product) || reader.contains(&normalized_display_name));
        let mut args = FluentArgs::new();
        args.set("bus", bus);
        args.set("port", port);
        let location = i18n::text_with_args("smartcard-usb-location-value", &args);
        readers.push((
            UsbReaderDetails {
                product: display_name,
                vendor_id,
                product_id,
                location,
            },
            reader_match,
        ));
    }
    readers
}

pub(crate) fn is_ccid_usb_device(path: &std::path::Path) -> bool {
    let Ok(interfaces) = std::fs::read_dir(path) else {
        return false;
    };
    interfaces.flatten().any(|interface| {
        std::fs::read_to_string(interface.path().join("bInterfaceClass"))
            .is_ok_and(|class| class.trim().eq_ignore_ascii_case("0b"))
    })
}

#[cfg(test)]
mod tests {
    use super::scan_ccid_usb_readers;
    use std::{fs, path::PathBuf};

    struct SysfsFixture(PathBuf);

    impl SysfsFixture {
        fn new() -> Self {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "gpui-pass-ccid-reader-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(root.join("bus/usb/devices")).unwrap();
            Self(root)
        }

        fn connect(&self, name: &str, vendor: &str, product_id: &str, class: &str) {
            let device = self.0.join("bus/usb/devices").join(name);
            let interface = device.join(format!("{name}:1.0"));
            fs::create_dir_all(&interface).unwrap();
            fs::write(device.join("idVendor"), vendor).unwrap();
            fs::write(device.join("idProduct"), product_id).unwrap();
            fs::write(device.join("product"), "OpenPGP Reader").unwrap();
            fs::write(device.join("manufacturer"), "Acme").unwrap();
            fs::write(interface.join("bInterfaceClass"), class).unwrap();
        }
    }

    impl Drop for SysfsFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn discovers_non_yubico_ccid_reader() {
        let sysfs = SysfsFixture::new();
        sysfs.connect("1-2", "1234\n", "5678\n", "0b\n");
        sysfs.connect("1-3", "1234\n", "0001\n", "03\n");

        let readers = scan_ccid_usb_readers(&sysfs.0, Some("Acme OpenPGP Reader"));

        assert_eq!(readers.len(), 1);
        let (reader, matches_gpg_name) = &readers[0];
        assert_eq!(reader.vendor_id, 0x1234);
        assert_eq!(reader.product_id, 0x5678);
        assert_eq!(reader.product, "Acme OpenPGP Reader");
        assert!(*matches_gpg_name);
    }
}
