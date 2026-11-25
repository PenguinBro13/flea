//! Send with LocalSend's dialogue: one centred card that owns the look, the pick and the verdict.
//!
//! The flyout this replaces hung discovery off the menu, so the menu had to stay open for the answer
//! to arrive and a transfer the person started had no window left to hear its verdict in. This card
//! is the other way round: it opens on a click, holds the keyboard, keeps asking discovery on a
//! cycle while it stands, hands the chosen device to the backend, and waits for the verdict with the
//! card still up. Escape leaves at any point and ends the job behind a transfer that is still out.
//!
//! The state machine itself is pure and lives in `flea::ui_logic_send_share::dialogue`; this module
//! is only the window half: what the card draws, the keys it answers and the backend lines it rides.
pub(crate) mod host;
pub(crate) mod keys;
pub(crate) mod layer;

#[cfg(test)]
mod tests;

use flea::ui_logic_send_share::dialogue::Dialogue;
use gpui::Task;

/// The one card over the panes, with the timer that keeps its device list fresh.
#[derive(Default)]
pub(crate) struct Card {
    pub model: Dialogue,
    /// The cycle's next wake. Dropping it stops the looking, which is how closing the card stops it.
    pub cycle: Option<Task<()>>,
}

impl Card {
    /// Whether the card stands over the window and owns the keyboard.
    pub fn showing(&self) -> bool {
        self.model.opened
    }

    /// Take the card down and stop looking, keeping nothing of the transfer behind.
    pub fn shut(&mut self) {
        self.cycle = None;
        self.model = Dialogue::default();
    }
}
