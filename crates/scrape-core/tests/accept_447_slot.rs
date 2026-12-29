//! Acceptance tests for #447: `StreamSlot`, the state machine shared by the bindings.

#![cfg(feature = "streaming")]

use std::assert_matches;

use scrape_core::{
    StreamingSoup, state,
    streaming::{SlotRefusal, StreamSlot},
};

fn slot() -> StreamSlot {
    StreamSlot::new(StreamingSoup::new())
}

fn take(slot: &mut StreamSlot) -> Result<StreamingSoup<state::Processing>, SlotRefusal> {
    slot.take(StreamingSoup::start)
}

fn refusal_of_take(slot: &mut StreamSlot) -> Option<SlotRefusal> {
    take(slot).err()
}

fn register(slot: &mut StreamSlot) -> Result<scrape_core::Result<()>, SlotRefusal> {
    slot.register(|soup| soup.on_element("a", |_| Ok(())).map(|_| ()))
}

#[test]
fn test_register_in_idle_forwards_the_handler_result() {
    let mut slot = slot();
    assert_matches!(register(&mut slot), Ok(Ok(())));
    let rejected = slot.register(|soup| soup.on_element("", |_| Ok(())).map(|_| ()));
    assert_matches!(rejected, Ok(Err(_)));
    assert_matches!(register(&mut slot), Ok(Ok(())), "a rejected selector keeps the slot idle");
}

#[test]
fn test_take_marks_the_slot_busy() {
    let mut slot = slot();
    let _processor = take(&mut slot).expect("idle slot");
    assert_matches!(refusal_of_take(&mut slot), Some(SlotRefusal::Busy));
    assert_matches!(register(&mut slot), Err(SlotRefusal::Busy));
}

#[test]
fn test_restore_returns_processor_without_restarting() {
    let mut slot = slot();
    let mut processor = take(&mut slot).expect("idle slot");
    processor.write(b"<a>").expect("write");
    drop(slot.restore(processor));
    assert_matches!(register(&mut slot), Err(SlotRefusal::Started));
    let restored = slot.take(|_| panic!("a running slot must not start again"));
    assert!(restored.is_ok());
}

#[test]
fn test_finish_refuses_later_calls_as_ended() {
    let mut slot = slot();
    let _processor = take(&mut slot).expect("idle slot");
    drop(slot.finish());
    assert_matches!(refusal_of_take(&mut slot), Some(SlotRefusal::Ended));
    assert_matches!(register(&mut slot), Err(SlotRefusal::Ended));
}

#[test]
fn test_fail_refuses_later_calls_as_failed() {
    let mut slot = slot();
    let _processor = take(&mut slot).expect("idle slot");
    drop(slot.fail());
    assert_matches!(refusal_of_take(&mut slot), Some(SlotRefusal::Failed));
    assert_matches!(register(&mut slot), Err(SlotRefusal::Failed));
}

#[test]
fn test_refusal_messages() {
    for (refusal, message) in [
        (SlotRefusal::Started, "handlers must be registered before the first write"),
        (SlotRefusal::Busy, "the stream cannot be used while it processes a chunk"),
        (SlotRefusal::Ended, "the stream has ended"),
        (SlotRefusal::Failed, "the stream failed on an earlier call"),
    ] {
        let error: &dyn std::error::Error = &refusal;
        assert_eq!(error.to_string(), message);
    }
}
