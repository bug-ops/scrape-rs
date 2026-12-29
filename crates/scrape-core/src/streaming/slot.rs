//! The lifecycle of a stream held behind a shared reference, as language bindings hold it.
//!
//! [`StreamingSoup`] enforces its states with types, which a foreign object cannot express.
//! [`StreamSlot`] is the runtime form of the same lifecycle, so that every binding refuses the
//! same calls with the same messages.

use super::parser::{StreamingSoup, state};
use crate::Result;

/// Why a [`StreamSlot`] refused a call.
///
/// The messages are meant to be shown to the caller of a binding as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SlotRefusal {
    /// A handler was registered after the first write.
    #[error("handlers must be registered before the first write")]
    Started,
    /// The stream is processing a chunk, so the call came from one of its handlers or from
    /// another thread.
    #[error("the stream cannot be used while it processes a chunk")]
    Busy,
    /// The stream was ended.
    #[error("the stream has ended")]
    Ended,
    /// An earlier call failed.
    #[error("the stream failed on an earlier call")]
    Failed,
}

/// A stream in whichever state it is, for owners that cannot track the state in types.
///
/// The owner keeps the slot in its own cell (`Mutex` or `RefCell`) and must not hold that cell
/// while a handler runs: [`take`](Self::take) hands the processor out and leaves the slot busy,
/// and [`restore`](Self::restore), [`finish`](Self::finish) or [`fail`](Self::fail) settles it
/// afterwards. Those three return the state they replace, so that it can be dropped after the
/// cell is released.
///
/// # Examples
///
/// ```
/// use scrape_core::{
///     StreamingSoup,
///     streaming::{SlotRefusal, StreamSlot},
/// };
///
/// let mut slot = StreamSlot::new(StreamingSoup::new());
/// slot.register(|soup| soup.on_element("a", |_| Ok(())).map(|_| ()))??;
///
/// let mut processor = slot.take(StreamingSoup::start)?;
/// processor.write(b"<a>x</a>")?;
/// drop(slot.restore(processor));
///
/// assert_eq!(slot.register(|_| Ok(())).err(), Some(SlotRefusal::Started));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct StreamSlot(Slot);

enum Slot {
    Idle(Box<StreamingSoup>),
    Running(Box<StreamingSoup<state::Processing>>),
    Busy,
    Ended,
    Failed,
}

impl StreamSlot {
    /// Creates a slot whose stream accepts handler registrations.
    #[must_use]
    pub fn new(soup: StreamingSoup) -> Self {
        Self(Slot::Idle(Box::new(soup)))
    }

    /// Runs a registration on the stream, returning its result.
    ///
    /// # Errors
    ///
    /// Returns the refusal if the stream no longer accepts handlers. The result of `register`
    /// is the value inside `Ok`, and an error there leaves the slot unchanged.
    pub fn register(
        &mut self,
        register: impl FnOnce(&mut StreamingSoup) -> Result<()>,
    ) -> std::result::Result<Result<()>, SlotRefusal> {
        match &mut self.0 {
            Slot::Idle(soup) => Ok(register(soup)),
            other => Err(other.refusal()),
        }
    }

    /// Takes the processor out to write to it, starting the stream with `start` if this is the
    /// first write. The slot is busy until it is settled.
    ///
    /// # Errors
    ///
    /// Returns the refusal if the slot is busy, ended or failed.
    pub fn take(
        &mut self,
        start: impl FnOnce(StreamingSoup) -> StreamingSoup<state::Processing>,
    ) -> std::result::Result<StreamingSoup<state::Processing>, SlotRefusal> {
        // A panic in `start` leaves the slot failed.
        match std::mem::replace(&mut self.0, Slot::Failed) {
            Slot::Idle(soup) => {
                let processor = start(*soup);
                self.0 = Slot::Busy;
                Ok(processor)
            }
            Slot::Running(processor) => {
                self.0 = Slot::Busy;
                Ok(*processor)
            }
            other => {
                let refusal = other.refusal();
                self.0 = other;
                Err(refusal)
            }
        }
    }

    /// Puts a processor back after a successful write, returning the replaced state.
    #[expect(
        clippy::return_self_not_must_use,
        reason = "dropping the replaced state at once is right unless the slot is behind a lock"
    )]
    pub fn restore(&mut self, processor: StreamingSoup<state::Processing>) -> Self {
        self.replace(Slot::Running(Box::new(processor)))
    }

    /// Records that the stream has ended, returning the replaced state.
    #[expect(
        clippy::return_self_not_must_use,
        reason = "dropping the replaced state at once is right unless the slot is behind a lock"
    )]
    pub fn finish(&mut self) -> Self {
        self.replace(Slot::Ended)
    }

    /// Records that a call failed, returning the replaced state.
    #[expect(
        clippy::return_self_not_must_use,
        reason = "dropping the replaced state at once is right unless the slot is behind a lock"
    )]
    pub fn fail(&mut self) -> Self {
        self.replace(Slot::Failed)
    }

    fn replace(&mut self, next: Slot) -> Self {
        Self(std::mem::replace(&mut self.0, next))
    }
}

impl Slot {
    /// Why a call that needs another state than this one is refused.
    const fn refusal(&self) -> SlotRefusal {
        match self {
            Self::Idle(_) | Self::Running(_) => SlotRefusal::Started,
            Self::Busy => SlotRefusal::Busy,
            Self::Ended => SlotRefusal::Ended,
            Self::Failed => SlotRefusal::Failed,
        }
    }
}

impl std::fmt::Debug for StreamSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = match self.0 {
            Slot::Idle(_) => "Idle",
            Slot::Running(_) => "Running",
            Slot::Busy => "Busy",
            Slot::Ended => "Ended",
            Slot::Failed => "Failed",
        };
        f.debug_tuple("StreamSlot").field(&format_args!("{state}")).finish()
    }
}
