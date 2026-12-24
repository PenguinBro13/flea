//! Send with LocalSend's dialogue: one card that holds the look, the choice, the transfer and its end.
//!
//! The flyout this replaces asked the backend while it was drawn and closed on the way out, so a
//! transfer the person started had no window left to speak in. This card is the opposite: it opens
//! when asked, keeps asking for a device while it stands, hands the transfer to the backend, waits
//! for the verdict, and only then leaves. Escape leaves at any point and, with a transfer out, ends
//! that transfer's job first.
//!
//! Nothing here touches a process, a port or a widget. The host in `g2/localsend_send` owns those
//! and reads the [`Effect`]s back out of every call.
// The transfer's half of the card, kept beside the state it reads and writes.
#[path = "dialogue_transfer.rs"]
mod transfer;

// A look at discovery costs one `localsend-cli` run that releases the port when it exits, so the
// card asks, takes the answer, lets the breath out, and asks again. Measured on the box: a device
// answers inside 1.2 s of the run starting, most of which is the CLI's own start.
pub const SCAN_EVERY: u64 = 2600;

/// Where the card stands, which decides its one caption line and whether Enter has somewhere to go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// A look is in flight and nothing has been heard yet.
    #[default]
    Looking,
    /// A look answered with no device on the LAN.
    Empty,
    /// Another LocalSend already owns discovery's port, so no look can answer.
    Refused,
    /// Devices are listed and one can be sent to.
    Ready,
    /// The transfer is with the backend.
    Sending,
    /// The transfer came back failed; the card stays so the person can read it.
    Failed,
}

impl Phase {
    /// Only a real failure reads in the error ink; a wait, an empty LAN and a refusal are news.
    pub fn urgent(self) -> bool {
        self == Self::Failed
    }

    /// Whether Enter has a device to send.
    pub fn pickable(self) -> bool {
        self == Self::Ready
    }

    /// Whether a transfer is out, which is when Escape ends the job instead of the card.
    pub fn sending(self) -> bool {
        self == Self::Sending
    }

    /// The caption's catalog key, None while the device list itself is the caption.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Self::Looking => Some("menu.localsend.looking"),
            Self::Empty => Some("menu.localsend.none"),
            Self::Refused => Some("menu.localsend.running"),
            Self::Ready | Self::Sending | Self::Failed => None,
        }
    }
}

/// What the card asks its host to do; each stands on its own, so the host may run them in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Ask discovery once more, now.
    Scan,
    /// Hand this device the paths the card opened with.
    Send { peer: String },
    /// End the backend job that carries the transfer, by the id its roots line named.
    Cancel { job: u64 },
    /// The card leaves. It is the last Effect of any call that ends it.
    Closed,
}

/// The card's whole state. One at a time, over the panes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dialogue {
    pub opened: bool,
    /// The pane backend the paths were taken from, which numbers its own LocalSend requests.
    pub side: usize,
    pub paths: Vec<String>,
    /// The devices the last look answered with, in the order it answered them, by the name a send carries.
    pub peers: Vec<String>,
    /// The rows as drawn: each name beside the address the wire paired it with.
    pub shows: Vec<String>,
    pub phase: Phase,
    /// The refusal or failure sentence; empty while there is nothing to say.
    pub note: String,
    /// The device Enter would send.
    pub cursor: usize,
    /// The device the transfer out stands for.
    pub peer: String,
    /// Our send request id, so the verdict and the job line can be matched to it.
    pub request: u64,
    /// The job the backend numbered for that request, once its roots line named it.
    pub job: Option<u64>,
}

impl Dialogue {
    /// Open over `paths` from `side` and ask for a look straight away.
    pub fn open(&mut self, side: usize, paths: Vec<String>) -> Vec<Effect> {
        *self = Self { opened: true, side, paths, ..Self::default() };
        vec![Effect::Scan]
    }

    /// Take what this side's sender knows about discovery. A transfer out owns the card meanwhile.
    /// `refused` is the backend's sentence for a look that could not run at all, which is not the same
    /// news as a look that ran and found nobody: that one is `Empty`, in the card's own words.
    /// Each device arrives as the wire pairs it: the name a send carries, and the address it answered
    /// from, which the row shows beside it but the send never takes.
    /// Returns whether the row list moved, so the caller knows to redraw.
    pub fn answer(
        &mut self,
        checking: bool,
        answered: bool,
        refused: Option<String>,
        peers: Vec<(String, String)>,
    ) -> bool {
        if !self.opened || matches!(self.phase, Phase::Sending | Phase::Failed) {
            return false;
        }
        let before = (
            self.phase,
            self.peers.clone(),
            self.shows.clone(),
            self.cursor,
            self.note.clone(),
        );
        // The CLI's own panel writes each row as "Name (address)"; the card draws the same pairing.
        self.shows = peers
            .iter()
            .map(|(name, address)| {
                if address.is_empty() {
                    name.clone()
                } else {
                    format!("{name} ({address})")
                }
            })
            .collect();
        self.peers = peers.into_iter().map(|(name, _)| name).collect();
        // The app holding the port has its own line in the catalog; anything else that stopped a look
        // is read in the backend's words, since no other sentence explains what went wrong.
        self.note = match &refused {
            Some(said) if said != super::localsend::RUNNING => said.clone(),
            _ => String::new(),
        };
        self.phase = match () {
            _ if !self.peers.is_empty() => Phase::Ready,
            _ if refused.is_some() => Phase::Refused,
            _ if checking => Phase::Looking,
            _ if answered => Phase::Empty,
            _ => Phase::Looking,
        };
        if self.phase != Phase::Ready {
            self.cursor = 0;
        } else if self.cursor >= self.peers.len() {
            self.cursor = self.peers.len() - 1;
        }
        // A device that went away mid-look is news the person should see redrawn.
        (self.phase, self.peers.clone(), self.shows.clone(), self.cursor, self.note.clone()) != before
    }

    /// The arrows walk the device list only; nothing else has a cursor.
    pub fn move_cursor(&mut self, step: i32) -> bool {
        if !self.phase.pickable() || self.peers.len() < 2 {
            return false;
        }
        let last = self.peers.len() - 1;
        let next = self.cursor as i64 + i64::from(step);
        // The list is short and the card is modal: the arrows stop at the ends rather than wrap.
        self.cursor = next.clamp(0, last as i64) as usize;
        true
    }

    /// Enter: send to the device under the cursor, or ask again when there is nothing to send to.
    pub fn confirm(&mut self) -> Vec<Effect> {
        if self.phase.pickable() {
            let Some(peer) = self.peers.get(self.cursor).cloned() else {
                return Vec::new();
            };
            self.peer = peer.clone();
            self.phase = Phase::Sending;
            self.note.clear();
            return vec![Effect::Send { peer }];
        }
        // On an empty LAN, on a refusal and under a wait Enter is the same ask the button makes.
        if matches!(self.phase, Phase::Empty | Phase::Refused) {
            self.phase = Phase::Looking;
            self.note.clear();
            return vec![Effect::Scan];
        }
        Vec::new()
    }

    /// The button under the cursor's device list: ask for another look.
    pub fn scan_again(&mut self) -> Vec<Effect> {
        if matches!(self.phase, Phase::Sending) || !self.opened {
            return Vec::new();
        }
        self.phase = Phase::Looking;
        self.note.clear();
        vec![Effect::Scan]
    }

    /// Escape, at any point. A transfer out gets its job ended before the card goes.
    pub fn leave(&mut self) -> Vec<Effect> {
        if !self.opened {
            return Vec::new();
        }
        self.opened = false;
        let mut effects = Vec::new();
        if self.phase == Phase::Sending {
            if let Some(job) = self.job {
                effects.push(Effect::Cancel { job });
            }
        }
        effects.push(Effect::Closed);
        effects
    }
}

#[cfg(test)]
#[path = "dialogue_tests.rs"]
mod tests;
