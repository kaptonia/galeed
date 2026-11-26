use super::*;

#[test]
fn two_sentences_said_at_once_are_both_shown_in_the_one_slot() {
    let mut slot = Toasts::new();
    let mut t = Toast::default();
    t.say_bad("无法读取链", "检查节点", "原话");
    t.say("已切换到身份");
    assert_eq!(t.waiting(), 2, "两句都等着交出");
    assert_eq!(t.hand(&mut slot, 0.0), Some(READ_MIN), "交出一句,另一句等");
    assert_eq!((slot.showing(), slot.showing_tone()), (Some("无法读取链"), Some(Tone::Bad)), "先说的那一句先上");
    assert_eq!(t.hand(&mut slot, 0.5), Some(READ_MIN - 0.5), "还没站够就不换下");
    assert_eq!(slot.showing(), Some("无法读取链"), "红句读得全");
    assert_eq!(t.hand(&mut slot, READ_MIN), None, "站够了才交下一句");
    assert_eq!((slot.showing(), slot.showing_tone()), (Some("已切换到身份"), Some(Tone::Note)));
    assert_eq!(t.waiting(), 0);
    assert_eq!((t.text.as_str(), t.tone), ("已切换到身份", Some(Tone::Note)), "最后说的那一句留给驱动门读");
}

#[test]
fn a_sentence_goes_at_once_when_the_slot_is_free() {
    let mut slot = Toasts::new();
    let mut t = Toast::default();
    t.say_alert("有一件到期", "");
    assert_eq!(t.hand(&mut slot, 0.0), None);
    assert_eq!(slot.showing_tone(), Some(Tone::Alert));
}
