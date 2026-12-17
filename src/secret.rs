use crate::Error;
use std::fmt;
use zeroize::Zeroizing;

pub(crate) const MAX_SECRET_BYTES: usize = 1024 * 1024;

/// Plaintext has no Clone/Display implementation; Debug is always redacted.
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    pub fn from_bytes(bytes: Zeroizing<Vec<u8>>) -> Result<Self, Error> {
        if bytes.len() > MAX_SECRET_BYTES {
            return Err(Error::SecretTooLarge);
        }
        std::str::from_utf8(&bytes).map_err(|_| Error::InvalidText)?;
        Ok(Self(bytes))
    }

    pub fn expose(&self) -> &str {
        std::str::from_utf8(&self.0).expect("UTF-8 checked on construction")
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}
