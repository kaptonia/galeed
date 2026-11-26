use super::{ScrollState, SCROLL_SIZES};

#[test]
fn the_text_size_keys_stop_at_their_ends() {
    let mut st = ScrollState::default();
    assert!(st.at_smallest() && !st.at_largest());
    st.smaller();
    assert_eq!(st.font_size(), SCROLL_SIZES[0].size(), "at the smallest it stays");
    for _ in 0..SCROLL_SIZES.len() + 2 {
        st.larger();
    }
    assert!(st.at_largest() && !st.at_smallest());
    assert_eq!(st.font_size(), SCROLL_SIZES[SCROLL_SIZES.len() - 1].size(), "at the largest it stays");
    st.smaller();
    assert_eq!(st.font_size(), SCROLL_SIZES[SCROLL_SIZES.len() - 2].size());
}
