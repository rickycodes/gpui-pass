use super::*;

impl PassApp {
    pub(crate) fn capture_card_status(&mut self, cx: &mut Context<Self>) {
        let observation = self
            .state
            .reveal
            .as_ref()
            .and_then(|(request, _)| {
                request
                    .progress
                    .card_observation()
                    .map(|observation| (observation, CardOperation::Reveal))
            })
            .or_else(|| {
                self.state.copy_pending.as_ref().and_then(|pending| {
                    pending
                        .worker
                        .progress
                        .card_observation()
                        .map(|observation| (observation, CardOperation::Copy))
                })
            })
            .or_else(|| {
                self.state.saving.as_ref().and_then(|save| {
                    save.worker.progress.card_observation().map(|observation| {
                        let operation = if save.kind == SaveKind::Edit {
                            CardOperation::SaveEdited
                        } else {
                            CardOperation::SaveGenerated
                        };
                        (observation, operation)
                    })
                })
            });
        let Some((observation, operation)) = observation else {
            return;
        };
        if self
            .state
            .card_status
            .last_observation
            .is_some_and(|last| observation.observed_at <= last)
        {
            return;
        }
        self.state.card_status.last_observation = Some(observation.observed_at);
        self.state.card_status.history.push_front(CardRecord {
            observation,
            operation,
        });
        self.state.card_status.history.truncate(12);
        cx.notify();
    }
}
