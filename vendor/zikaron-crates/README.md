# ZIKARON core and chain-reading snapshot

A frozen copy of five of ZIKARON's crates, all from one commit: `zikaron` (the `zikaron/2` ledger core), `zikaron-anchor`
(the node table, asking several nodes and judging their answers, heads and times, logs, proofs, choosing a nonce),
`zikaron-net` (the transport), `zikaron-together` (reading several chains at once) and `zikaron-os` (the system calls
they rest on), together with their `.cargo/config.toml`, `rust-toolchain.toml` and `Cargo.lock`. Their bytes are
ZIKARON's and are not edited here; this directory's `Cargo.toml` and this note are this product's wiring.

The identity face (`galeed-face`, component `face-core`) and the record packages are built on the core. The chain is read
through three of this product's crates, `galeed-chain`, `galeed-net` and `galeed-together`, which re-export the
snapshot's reads and hold what is this product's own: its name, its environment variables, its anchor event, its gas
ceiling, its deployment table and the form its logs are kept in. No other crate calls the snapshot's chain reading
directly.

The snapshot is not a member of the root workspace (the root `Cargo.toml` excludes `vendor`); this product's crates
depend on it by path, on the core under the key `zikaron-core` (`zikaron_core` in code), apart from this product's own
core `galeed`. When cargo builds a crate under `vendor/` it reads only the root workspace's configuration, so the root
`.cargo/config.toml` gives `ZIKARON_TRACE_CAP_BYTES` and `ZIKARON_LOOPBACK_ONLY` as well, with the values this
snapshot's own file gives.

To build or test it alone, copy this directory elsewhere (its `Cargo.lock` is that of ZIKARON's whole workspace, and
running cargo here would rewrite it) and run `cargo test --release -p zikaron -p zikaron-anchor -p zikaron-net
-p zikaron-together -p zikaron-os` in the copy, with `ZIKARON_LOOPBACK_ONLY=1` in the environment.
