use super::*;

pub(crate) static YUBIKEY_5_NFC_IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/yubikey/yubikey-5-nfc.webp"
        ))
        .to_vec(),
    ))
});
pub(crate) static YUBIKEY_5C_NFC_IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/yubikey/yubikey-5c-nfc.webp"
        ))
        .to_vec(),
    ))
});
pub(crate) static YUBIKEY_5C_IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/yubikey/yubikey-5c.webp"
        ))
        .to_vec(),
    ))
});
pub(crate) static YUBIKEY_5_NANO_IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/yubikey/yubikey-5-nano.webp"
        ))
        .to_vec(),
    ))
});
pub(crate) static YUBIKEY_5C_NANO_IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/yubikey/yubikey-5c-nano.webp"
        ))
        .to_vec(),
    ))
});
pub(crate) static YUBIKEY_5CI_IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/yubikey/yubikey-5ci.webp"
        ))
        .to_vec(),
    ))
});

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct YubiKeyInfo {
    pub(crate) device_type: Option<String>,
    pub(crate) firmware_version: Option<String>,
    pub(crate) form_factor: Option<String>,
}
