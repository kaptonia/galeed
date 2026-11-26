pub fn new_run() {
    crate::endpoints::forget_lacks();
    for place in crate::consensus::served_places() {
        crate::patience::forget_answered(&place);
    }
    crate::consensus::forget_serving();
    crate::nodes::forget_replay_order();
    crate::ahead::forget_halvings();
    crate::endpoints::forget_limits();
}
