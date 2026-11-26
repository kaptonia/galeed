use galeed_glue::door::{Reply, Request, FORM};

#[test]
fn the_frames_the_refusals_start_from_read_when_put_right() {
    assert!(Reply::of_bytes(format!(r#"{{"form":"{FORM}","reply":"closed"}}"#).as_bytes()).is_some(), "此 form 的 closed 读得出");
    assert!(Reply::of_bytes(format!(r#"{{"form":"{FORM}","reply":"other"}}"#).as_bytes()).is_none());
    assert!(Request::of_bytes(format!(r#"{{"args":[["a","b"]],"form":"{FORM}","home":"/h","verb":"v"}}"#).as_bytes()).is_some(), "成对即读得出");
    assert!(Request::of_bytes(format!(r#"{{"args":[["a"]],"form":"{FORM}","home":"/h","verb":"v"}}"#).as_bytes()).is_none());
}
