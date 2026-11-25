//! The end of a transfer, and the one line the card says about where it stands.
//!
//! The other half of the card holds the look and the choice; this half is what happens once a
//! device has taken the paths: the job it became, the verdict it came back with, and the caption.
use super::{Dialogue, Effect, Phase};
use crate::i18n::I18n;

impl Dialogue {
    /// The send went out under `request`; nothing shows until the verdict, but its job can be named.
    pub fn sent(&mut self, request: u64) {
        self.request = request;
        self.job = None;
    }

    /// The roots line named the job that carries `request`, which is how Escape can end it.
    pub fn bind_job(&mut self, request: u64, job: u64) -> bool {
        if self.request == 0 || request != self.request || self.job == Some(job) {
            return false;
        }
        self.job = Some(job);
        true
    }

    /// The send never left the front end. The card stays and reads the sentence as a failure.
    pub fn stall(&mut self, note: String) {
        self.phase = Phase::Failed;
        self.note = note;
        self.request = 0;
        self.job = None;
        self.peer.clear();
    }

    /// The transfer's verdict. A success closes; a failure keeps the card up and says why.
    pub fn verdict(&mut self, ok: bool, reason: String) -> Vec<Effect> {
        if self.phase != Phase::Sending {
            return Vec::new();
        }
        self.request = 0;
        self.job = None;
        self.peer.clear();
        if ok {
            self.opened = false;
            return vec![Effect::Closed];
        }
        self.phase = Phase::Failed;
        self.note = reason;
        Vec::new()
    }

    /// The backend went away under the card, which leaves it nothing to wait for.
    pub fn backend_gone(&mut self) -> Vec<Effect> {
        if !self.opened {
            return Vec::new();
        }
        self.opened = false;
        vec![Effect::Closed]
    }

    /// The card's one caption line: the phase's sentence, the failure read in the error ink, or
    /// nothing at all while the device list under it is the whole message.
    pub fn caption(&self, i18n: &I18n) -> String {
        if !self.note.is_empty() {
            return self.note.clone();
        }
        match self.phase.key() {
            Some(key) => i18n.tr(key),
            None if self.phase == Phase::Sending => {
                crate::ui_logic_send_share::localsend::sending(i18n, &self.peer, &self.paths)
            }
            _ => String::new(),
        }
    }
}
