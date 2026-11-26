#![forbid(unsafe_code)]

use galeed_cli::args::Args;
use galeed_cli::{out, verbs};

fn main() {
    app::desk_port::install();
    let argv: Vec<std::ffi::OsString> = galeed_cli::cmd::places_of(app::desk_door::home_arg(std::env::args_os().skip(1).collect()));
    let a = Args::read(argv);
    let _round = galeed_chain::phase::open();
    out::emit(verbs::run(&a))
}
