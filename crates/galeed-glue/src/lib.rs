#![forbid(unsafe_code)]

pub const V2: &str = "V2";

pub fn seam_v2() {
    galeed::trace::mark(V2);
}

pub mod book;
pub mod container;
pub mod door;
pub mod doorrules;
pub mod doorverbs;
pub mod face;
pub mod landing;
pub mod names;
pub mod onefile;
pub mod pack;
pub mod read;
pub mod sealed;

pub mod kitpath;
