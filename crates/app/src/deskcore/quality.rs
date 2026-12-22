use crate::lang::Key;

pub(crate) fn label_key(label: &str) -> Key {
    Key::of_board_label(label).unwrap_or(Key::CheckTokenOther)
}
