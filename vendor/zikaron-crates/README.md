# ZIKARON core snapshot

A frozen copy of ZIKARON's core crate `zikaron` (the `zikaron/2` ledger core: `entry` and `v2::entry` with the
`cryptox`, `hexfmt`, `json` and `tokens` modules they rest on, `trace`, `audit` and `v2::audit`, the `zk1` and `zk2`
binaries and two test files), together with its `.cargo/config.toml` (whose `[env]` gives `ZIKARON_TRACE_CAP_BYTES`,
read by `zikaron` at compile time with `env!`), `rust-toolchain.toml` and `Cargo.lock`. Its bytes are ZIKARON's and are
not edited here; this directory's `Cargo.toml` and this note are this product's wiring.

The identity face (`galeed-face`, component `face-core`) is built on this core: the entry acceptance, canonical bytes,
messages and digests a consent is signed over all go through its public interface, and this product keeps no second
copy of them.

The snapshot is not a member of the root workspace (the root `Cargo.toml` excludes `vendor`). A crate of this product
depends on it by path under the key `zikaron-core` (`zikaron_core` in code), apart from this product's own core
`galeed`. When cargo builds a crate under `vendor/` it reads only the root workspace's configuration, so the root
`.cargo/config.toml` gives `ZIKARON_TRACE_CAP_BYTES` as well, with the value this snapshot's own file gives.

To build it alone, copy this directory elsewhere (its `Cargo.lock` is that of ZIKARON's whole workspace, and running
cargo here would rewrite it) and run `cargo build --release -p zikaron` in the copy.
