# Local data standard (GALEED Desk) · where it lives

This file is kept only so that the places naming it still lead somewhere. The local data standard GALEED Desk
follows, the family component `local-seal`'s, is `crates/app/local-data-standard.md`: there the envelope's algorithm
byte is `2` (XChaCha20-Poly1305 under the keyed name scheme), and the envelope is `crates/galeed-seal/src/envelope.rs`.
This crate (`galeed-store`) holds no envelope of its own; its door to a sealed data directory is `src/local.rs`, which
asks the sealed layer.
