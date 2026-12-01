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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardConnection {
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

#[derive(Clone)]
pub(crate) enum ParsedCardStatus {
    Detected(CardDetails),
    NotDetected,
    Unrecognized,
}
