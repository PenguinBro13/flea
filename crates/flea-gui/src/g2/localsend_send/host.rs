//! The window half of the LocalSend card: what its Effects do, and the backend lines that drive it.
use crate::{
    g2::send_share::{join::Pipe, seams::Action},
    state::Shell,
};
use flea::{
    jsondoc::Json,
    ui_logic_send_share::{
        dialogue::{Effect, Phase, SCAN_EVERY},
        localsend,
        providers::Role,
    },
};
use gpui::{Context, Window};
use std::time::Duration;

impl Shell {
    /// The menu retires and the card takes the job: it opens over `paths` from `side` and looks now.
    pub(crate) fn localsend_open(
        &mut self,
        side: usize,
        paths: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() || !self.has_backend(side) {
            return;
        }
        let effects = self
            .menu
            .providers
            .localsend
            .model
            .open(side, paths.to_vec());
        cx.notify();
        self.localsend_effects(effects, window, cx);
    }

    /// Whether the card stands over the window, which is also what makes it hold the keyboard.
    pub(crate) fn localsend_showing(&self) -> bool {
        self.menu.providers.localsend.showing()
    }

    /// Run what the card asked for, in the order it asked; its state is already updated by then.
    pub(super) fn localsend_effects(
        &mut self,
        effects: Vec<Effect>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for effect in effects {
            match effect {
                Effect::Scan => self.localsend_look(window, cx),
                Effect::Send { peer } => self.localsend_send(&peer, window, cx),
                Effect::Cancel { job } => self.localsend_cancel(job, cx),
                Effect::Closed => self.localsend_retire(cx),
            }
        }
    }

    /// Ask discovery once. One `localsend-cli` run answers and exits, which is what frees the port.
    pub(super) fn localsend_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (side, sending) = (
            self.menu.providers.localsend.model.side,
            self.menu.providers.localsend.model.phase == Phase::Sending,
        );
        if !self.localsend_showing() || sending {
            return;
        }
        // A pane that lost its backend can answer nothing, so the card has no reason to stay.
        if !self.has_backend(side) {
            self.localsend_retire(cx);
            return;
        }
        let backend = self.panes[side]
            .as_ref()
            .and_then(|host| host.backend.as_ref());
        self.menu.providers.sides[side].scan_localsend(&Pipe(backend));
        self.localsend_breathe(window, cx);
    }

    /// Queue the next look while the card stands. Only one wake is ever in flight.
    fn localsend_breathe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.localsend_showing() || self.menu.providers.localsend.cycle.is_some() {
            return;
        }
        let wake = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SCAN_EVERY))
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                shell.menu.providers.localsend.cycle = None;
                shell.localsend_look(window, cx);
            });
        });
        self.menu.providers.localsend.cycle = Some(wake);
    }

    /// Hand the chosen device the paths the card opened with, and keep its request id for the verdict.
    fn localsend_send(&mut self, peer: &str, window: &mut Window, cx: &mut Context<Self>) {
        let side = self.menu.providers.localsend.model.side;
        let paths = self.menu.providers.localsend.model.paths.clone();
        let backend = self.panes[side]
            .as_ref()
            .and_then(|host| host.backend.as_ref());
        let waiting = self.menu.providers.sides[side].send_count();
        let actions = self.menu.providers.sides[side].send_localsend(
            &Pipe(backend),
            peer,
            &paths,
            &self.locale.catalog,
        );
        let refused = actions.iter().find_map(|action| match action {
            Action::Say(sentence, true) => Some(sentence.clone()),
            _ => None,
        });
        let request = self.menu.providers.sides[side].send_asked_after(waiting);
        self.provider_actions(side, actions, window, cx);
        match request.filter(|_| refused.is_none()) {
            Some(request) => self.menu.providers.localsend.model.sent(request),
            // Nothing went out, so the card keeps the sentence rather than losing it to the footer.
            None => {
                let note =
                    refused.unwrap_or_else(|| self.locale.catalog.tr("send.providers.empty"));
                self.menu.providers.localsend.model.stall(note)
            }
        }
        cx.notify();
    }

    /// End the backend job that carries the transfer, the same line the Jobs card's Cancel writes.
    fn localsend_cancel(&mut self, job: u64, cx: &mut Context<Self>) {
        let side = self.menu.providers.localsend.model.side;
        self.menu_send(
            side,
            format!(r#"{{"c":"jobs","op":"cancel","id":{job}}}"#),
            cx,
        );
    }

    /// Take the card down; dropping the wake is what stops the looking.
    fn localsend_retire(&mut self, cx: &mut Context<Self>) {
        self.menu.providers.localsend.shut();
        cx.notify();
    }

    /// Put what this side's sender knows about discovery onto the card.
    fn localsend_sync(&mut self, cx: &mut Context<Self>) {
        let side = self.menu.providers.localsend.model.side;
        let (checking, answered, refused, peers) = {
            let sender = &self.menu.providers.sides[side];
            let reason = sender.localsend_reason();
            (
                sender.localsend_checking(),
                sender.localsend_answered(),
                // An empty network is the one reason that is not a refusal: nobody answered, which is
                // the card's own sentence. Anything else the CLI managed to say is worth repeating.
                (!reason.is_empty() && reason != localsend::NO_DEVICES).then(|| reason.to_string()),
                sender
                    .peers_for(Role::LocalSend)
                    .iter()
                    .map(|peer| peer.label.clone())
                    .collect(),
            )
        };
        if self
            .menu
            .providers
            .localsend
            .model
            .answer(checking, answered, refused, peers)
        {
            cx.notify();
        }
    }

    /// A LocalSend line landed: the look's answer, the job behind our send, or the transfer's verdict.
    pub(crate) fn localsend_reply(
        &mut self,
        side: usize,
        kind: &str,
        id: u64,
        reply: &Json,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (side_of_card, request) = (
            self.menu.providers.localsend.model.side,
            self.menu.providers.localsend.model.request,
        );
        if !self.localsend_showing() || side_of_card != side {
            return;
        }
        match kind {
            "localsendpeers" => {
                self.localsend_sync(cx);
                self.localsend_breathe(window, cx);
            }
            // The job's own roots line names the request it carries, which is how Escape can end it.
            "roots"
                if request != 0
                    && reply.get("job").and_then(Json::as_bool) == Some(true)
                    && number(reply, "requestId") == Some(request) =>
            {
                self.menu.providers.localsend.model.bind_job(request, id);
            }
            "localsendsent" if request != 0 && id == request => {
                let ok = reply.get("ok").and_then(Json::as_bool) == Some(true);
                let reason = reply
                    .get("reason")
                    .and_then(Json::as_str)
                    .unwrap_or_default();
                let note = localsend::verdict(&self.locale.catalog, false, reason);
                let effects = self.menu.providers.localsend.model.verdict(ok, note);
                self.localsend_effects(effects, window, cx);
            }
            _ => {}
        }
    }

    /// The backend went away under the card, which leaves it nothing to wait for.
    pub(crate) fn localsend_backend_gone(&mut self, side: usize, cx: &mut Context<Self>) {
        if !self.localsend_showing() || self.menu.providers.localsend.model.side != side {
            return;
        }
        self.localsend_retire(cx);
    }

    fn has_backend(&self, side: usize) -> bool {
        self.panes
            .get(side)
            .is_some_and(|host| host.as_ref().is_some_and(|host| host.backend.is_some()))
    }
}

// A count a reply carries, which jsondoc hands back as the text of its number.
fn number(reply: &Json, key: &str) -> Option<u64> {
    reply
        .get(key)
        .and_then(Json::as_f64)
        .map(|value| value as u64)
}
