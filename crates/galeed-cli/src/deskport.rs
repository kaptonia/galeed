use crate::args::Args;
use crate::out::Answer;

pub fn is_local(verb: &str) -> bool {
    crate::app_own::is_local(verb)
}

pub(crate) fn through_desk(_a: &Args) -> Option<Answer> {
    None
}
