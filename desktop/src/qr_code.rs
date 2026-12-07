use qrcodegen::{QrCode, QrCodeEcc};
use std::sync::Arc;
use zeroize::Zeroizing;

const MAX_BINARY_QR_PAYLOAD_BYTES: usize = 2_953;

#[derive(Clone)]
pub(crate) struct QrCodeImage {
    pub(crate) size: usize,
    pub(crate) modules: Arc<Zeroizing<Vec<u8>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QrCodeError {
    PayloadTooLarge,
}

impl QrCodeImage {
    pub(crate) fn for_entry(secret: &str) -> Result<Self, QrCodeError> {
        let first_line = match secret.split_once('\n') {
            Some((line, _)) => line.strip_suffix('\r').unwrap_or(line),
            None => secret,
        };
        Self::encode(first_line.as_bytes())
    }

    pub(crate) fn for_generated(secret: &str) -> Result<Self, QrCodeError> {
        Self::encode(secret.as_bytes())
    }

    fn encode(payload: &[u8]) -> Result<Self, QrCodeError> {
        if payload.len() > MAX_BINARY_QR_PAYLOAD_BYTES {
            return Err(QrCodeError::PayloadTooLarge);
        }
        let code = QrCode::encode_binary(payload, QrCodeEcc::Low)
            .map_err(|_| QrCodeError::PayloadTooLarge)?;
        let size = code.size() as usize;
        let mut modules = Zeroizing::new(Vec::with_capacity(size * size));
        for y in 0..size {
            for x in 0..size {
                modules.push(u8::from(code.get_module(x as i32, y as i32)));
            }
        }
        Ok(Self {
            size,
            modules: Arc::new(modules),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_same_code(left: &QrCodeImage, right: &QrCodeImage) {
        assert_eq!(left.size, right.size);
        assert_eq!(left.modules.as_slice(), right.modules.as_slice());
    }

    #[test]
    fn entry_qr_encodes_only_the_first_utf8_line() {
        let entry = QrCodeImage::for_entry("pāss🔑\r\nuser: alice\nnotes").unwrap();
        let first_line = QrCodeImage::for_generated("pāss🔑").unwrap();
        assert_same_code(&entry, &first_line);

        let whole_entry = QrCodeImage::for_generated("pāss🔑\r\nuser: alice\nnotes").unwrap();
        assert_ne!(entry.modules.as_slice(), whole_entry.modules.as_slice());
    }

    #[test]
    fn generated_password_qr_encodes_the_complete_value() {
        let generated = QrCodeImage::for_generated("two words 42").unwrap();
        let expected = QrCodeImage::encode(b"two words 42").unwrap();
        assert_same_code(&generated, &expected);
        assert_ne!(
            generated.modules.as_slice(),
            QrCodeImage::encode(b"two").unwrap().modules.as_slice()
        );
    }

    #[test]
    fn maximum_binary_payload_fits_and_the_next_byte_is_rejected() {
        let maximum = "x".repeat(MAX_BINARY_QR_PAYLOAD_BYTES);
        assert!(QrCodeImage::for_generated(&maximum).is_ok());

        let oversized = "x".repeat(MAX_BINARY_QR_PAYLOAD_BYTES + 1);
        assert!(matches!(
            QrCodeImage::for_generated(&oversized),
            Err(QrCodeError::PayloadTooLarge)
        ));
    }
}
