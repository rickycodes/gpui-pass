use super::*;

pub(super) type MoveResult = Result<bool, Error>;
type SaveResult = Result<(Entry, Option<Secret>), Error>;

/// Keep cancellation tied to ownership of the result, even when a screen closes.
pub(super) struct Worker<T> {
    pub cancellation: Cancellation,
    pub progress: OperationProgress,
    pub receiver: Receiver<T>,
}

impl<T: Send + 'static> Worker<T> {
    pub fn start(
        status: OperationStatus,
        work: impl FnOnce(&Cancellation, &OperationProgress) -> T + Send + 'static,
    ) -> Self {
        let cancellation = Cancellation::default();
        let progress = OperationProgress::new(status);
        let worker_cancel = cancellation.clone();
        let worker_progress = progress.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(work(&worker_cancel, &worker_progress));
        });
        Self {
            cancellation,
            progress,
            receiver,
        }
    }
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SaveKind {
    Edit,
    Create { pass_default: bool },
    Replace { pass_default: bool },
}

impl SaveKind {
    pub fn generates_password(self) -> bool {
        match self {
            Self::Edit => false,
            Self::Create { pass_default } | Self::Replace { pass_default } => pass_default,
        }
    }
}

pub(super) struct PendingSave {
    pub kind: SaveKind,
    pub close_composer: bool,
    pub worker: Worker<SaveResult>,
}

impl PendingSave {
    pub fn start(
        kind: SaveKind,
        status: OperationStatus,
        work: impl FnOnce(&Cancellation, &OperationProgress) -> SaveResult + Send + 'static,
    ) -> Self {
        Self {
            kind,
            close_composer: false,
            worker: Worker::start(status, work),
        }
    }
}

pub(super) struct PendingMove {
    pub destination: Entry,
    pub worker: Worker<MoveResult>,
}

pub(super) struct PendingCopy {
    pub entry: Entry,
    pub worker: Worker<Result<Secret, Error>>,
}
