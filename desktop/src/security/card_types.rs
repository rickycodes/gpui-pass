use super::*;

#[derive(Clone, Copy)]
pub(crate) struct CardRecord {
    pub(crate) observation: CardObservation,
    pub(crate) operation: CardOperation,
}

#[derive(Clone, Copy)]
pub(crate) enum CardOperation {
    Reveal,
    Copy,
    SaveEdited,
    SaveGenerated,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CardConnection {
    #[default]
    Checking,
    Connected,
    NotDetected,
    NoReader,
    Busy,
    Unavailable,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CardDetails {
    pub(crate) application: String,
    pub(crate) reader: Option<String>,
    pub(crate) version: Option<String>,
    pub(crate) manufacturer: Option<String>,
    pub(crate) key_attributes: Vec<String>,
    pub(crate) pin_retries: Option<[u32; 3]>,
    pub(crate) signature_count: Option<u64>,
}

pub(crate) struct CardProbeResult {
    pub(crate) connection: CardConnection,
    pub(crate) details: Option<CardDetails>,
}

#[derive(Clone, Copy)]
pub(crate) enum CardWatchEvent {
    Ready,
    Status(Option<bool>),
    Failed,
}

pub(crate) struct CardWatcher {
    pub(crate) child: Arc<Mutex<Child>>,
    pub(crate) events: Receiver<CardWatchEvent>,
}

pub(crate) enum UsbCardEvent {
    Devices(HashSet<String>),
    Failed,
}

pub(crate) struct UsbCardWatcher {
    pub(crate) child: Arc<Mutex<Child>>,
    pub(crate) events: Receiver<UsbCardEvent>,
}

impl Drop for CardWatcher {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

impl Drop for UsbCardWatcher {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

#[derive(Clone)]
pub(crate) struct UsbReaderDetails {
    pub(crate) product: String,
    pub(crate) vendor_id: u16,
    pub(crate) product_id: u16,
    pub(crate) location: String,
}

impl UsbReaderDetails {
    pub(crate) fn is_yubico(&self) -> bool {
        self.vendor_id == 0x1050
    }
}

#[derive(Clone)]
pub(crate) enum ParsedCardStatus {
    Detected(CardDetails),
    NotDetected,
    Unrecognized,
}

#[derive(Default)]
pub(crate) struct GpgCardWatcherState {
    pub(crate) watcher: Option<CardWatcher>,
    pub(crate) supported: Option<bool>,
    pub(crate) retry_at: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct YubiKeyUsbWatcherState {
    pub(crate) watcher: Option<UsbCardWatcher>,
    pub(crate) retry_at: Option<Instant>,
    pub(crate) present: Option<bool>,
    pub(crate) last_scan: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct GpgCardProbeState {
    pub(crate) check: Option<CardProbe<CardProbeResult>>,
    pub(crate) last_checked: Option<Instant>,
    pub(crate) retry_at: Option<Instant>,
    pub(crate) detail_retry_at: Option<Instant>,
    pub(crate) refresh_pending: bool,
}

#[derive(Default)]
pub(crate) struct YubiKeyInfoProbeState {
    pub(crate) check: Option<CardProbe<YubiKeyInfo>>,
}

#[derive(Default)]
pub(crate) struct CardProbeState {
    pub(crate) gpg: GpgCardProbeState,
    pub(crate) yubikey: YubiKeyInfoProbeState,
    pub(crate) polling_paused: bool,
}

impl CardProbeState {
    pub(crate) fn running(&self) -> bool {
        self.gpg.check.is_some() || self.yubikey.check.is_some()
    }
}

#[derive(Default)]
pub(crate) struct CardStatusState {
    pub(crate) history: VecDeque<CardRecord>,
    pub(crate) last_observation: Option<Instant>,
    pub(crate) connection: CardConnection,
    pub(crate) details: Option<CardDetails>,
}

#[derive(Default)]
pub(crate) struct YubiKeyStatusState {
    pub(crate) info: Option<YubiKeyInfo>,
    pub(crate) usb_reader: Option<UsbReaderDetails>,
}

impl YubiKeyStatusState {
    pub(crate) fn usb_product_id(&self) -> Option<u16> {
        self.usb_reader
            .as_ref()
            .filter(|reader| reader.is_yubico())
            .map(|reader| reader.product_id)
    }
}
