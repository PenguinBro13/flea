//! What the LocalSend card may ask of the side it opened over: the refusal it met, and which send
//! it is waiting on a verdict for. The card numbers nothing itself; it reads these back.
use super::ProviderSend;

impl ProviderSend {
    // The last scan met the LocalSend app holding discovery's port, which the card says neutrally.
    pub fn localsend_running(&self) -> bool {
        self.ls_running
    }

    /// How many sends the side has started, so a caller can spot the one it just asked for.
    pub fn send_count(&self) -> usize {
        self.sends.len()
    }

    /// The request of the send that went out since `before`, which is the verdict the card waits for.
    pub fn send_asked_after(&self, before: usize) -> Option<u64> {
        self.sends.get(before).map(|send| send.request)
    }
}
