# Galeed

[中文](README.md) | English

Version 0.1.6

Galeed is a desktop application for your own machine: the judge's workbench for the Galeed protocol. One app holds three seats. A judge publishes a covenant, takes cases from the venues that covenant declares, rules on them, and dispatches tasks to verifiers; a guild publishes the roster of its judges, reviews members and engages panels for venues; a verifier carries out the tasks judges dispatch, issues exit passes, and writes and signs reports. Each seat has its own key and its own signed, append-only ledger, anchored by a transaction to the registry contract on an Ethereum chain; whoever is handed a covenant, a ruling, a roster, a pass or a report can check it against the chain themselves, on any machine.

The `galeed` command line does on its own what the window does: every seat's work, the key store's identities and keys, local records and reading the chain, one verb per action, each run answering one canonical JSON value on standard output; only changing or recovering the passcode, restoring a whole-machine backup, auto-lock, the refresh interval, the language and the appearance are the window's alone; on a machine without a window, `vault-init` makes the key store. With `--home`, a verb is handed to the running, unlocked desktop through its local door: the command line holds no key and needs no passcode, and the window shows at once what was done. With "With a credential" turned on in the app's Settings > Command line and AI control, the command line reads and writes the desktop's sealed data itself, with the credential the desktop wrote and a program key of its own (the `GALEED_DESK_CLI_PASS` environment variable), whether the desktop is open or not. `galeed mcp` lets an AI app call these verbs through the Model Context Protocol (MCP): each tool call is one verb of the command line, going the same two ways, with no right of its own, and no tool takes a private key; the configuration is copied with "Connect an AI app" in Settings > Command line and AI control.

> The `main` branch is in development; the stable version is on the [`stable`](https://github.com/kaptonia/galeed/tree/stable) branch and the
> [release page](https://github.com/kaptonia/galeed/releases).

## Download

The 0.1.6 packages ([release page](https://github.com/kaptonia/galeed/releases/tag/v0.1.6)):

| Platform | Download |
|---|---|
| macOS (Apple silicon, macOS 11 or later) | [`GALEED-0.1.6-macos-arm64.dmg`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-macos-arm64.dmg) · [`.pkg` installer](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-macos-arm64.pkg) |
| Windows 10 / 11 (x86_64) | [`GALEED-0.1.6-windows-x86_64.msi`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-windows-x86_64.msi) · [`zip`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-windows-x86_64.zip) |
| Linux (x86_64, glibc 2.31 or later) | [`galeed-desk_0.1.6_amd64.deb`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-desk_0.1.6_amd64.deb) · [`AppImage`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-x86_64.AppImage) |
| Linux servers (command line only, x86_64 / aarch64) | [`galeed-0.1.6-linux-x86_64-musl.tar.gz`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-0.1.6-linux-x86_64-musl.tar.gz) · [`galeed-0.1.6-linux-aarch64-musl.tar.gz`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-0.1.6-linux-aarch64-musl.tar.gz) |
| Source | [`galeed-0.1.6-src.tar.gz`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-0.1.6-src.tar.gz) |

Latest preview release: [`0.1.6.1`](https://github.com/kaptonia/galeed/releases/tag/v0.1.6.1) (not anchored).

After downloading, check the SHA-256 against [`SHA256SUMS.txt`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/SHA256SUMS.txt), then install as described under "Install" below.

## Platforms

- macOS on Apple silicon (`.dmg` and `.pkg` installers)
- Linux on x86_64 (`.deb` and AppImage packages)
- Linux servers on x86_64 and aarch64 (static command-line-only packages, without the window)
- Windows 10 and 11 on x86_64 (an `.msi` installer and a zip)

Every push to `main` and every pull request is built and tested on macOS, Linux and Windows with release builds of `cargo build` and `cargo test --workspace` (`.github/workflows/test.yml`); the Windows cell is not required to pass until it has also passed on a Windows machine.

## Networks

Four chains come preset: Ethereum mainnet, the Sepolia testnet, OP Mainnet and Base; a custom chain can be added too, taken only once the registry and the succession book pass a check on it. Every chain uses the same two contracts, at the same addresses:

- The registry contract `GaleedRegistry`: `0x5dA2894FC5260832330305f50F948401b3C904d8` (a fixed factory and salt; runtime codeHash `0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443`). A ledger's anchors, the judge document, and a guild's roster, card and covenant are sent here.
- The succession book `GaleedSuccessionBook`: `0x3db7c505dd25361f1a66f6c5bd96b48df27f668c` (deployed through the public CREATE2 deployer; runtime codeHash `0xdb3293b42187b8b7270e62d5eaafee45af02c9caf3a0c8fe376cb4195f2f6aca`). A seat's key changes are recorded here, and readers take an address's current key from it.

| Network | Chain ID | Registry start block | Succession book start block | Preset nodes |
|---|---|---|---|---|
| Ethereum mainnet | 1 | 26496122 | 26387027 | `https://rpc.mevblocker.io`<br>`https://ethereum-rpc.publicnode.com`<br>`https://1rpc.io/eth`<br>`https://mainnet.gateway.tenderly.co` |
| Sepolia testnet | 11155111 | 11936067 | 11998635 | `https://rpc.sepolia.ethpandaops.io`<br>`https://ethereum-sepolia-rpc.publicnode.com`<br>`https://sepolia.drpc.org`<br>`https://sepolia.gateway.tenderly.co` |
| OP Mainnet | 10 | 160086536 | 159372716 | `https://mainnet.optimism.io`<br>`https://optimism-rpc.publicnode.com`<br>`https://1rpc.io/op`<br>`https://optimism.gateway.tenderly.co` |
| Base | 8453 | 70877419 | 70877371 | `https://mainnet.base.org`<br>`https://base-rpc.publicnode.com`<br>`https://1rpc.io/base`<br>`https://base.gateway.tenderly.co` |

Each home is made on a ledger root chain chosen when it is made (in the first-run wizard's seat step, "Ethereum mainnet" or "Custom", or "Test mode" fixed on Sepolia; the same on the "New identity" and "Import key" sheets; the command line without `--chain` takes Ethereum mainnet) and stays on it: the chain ID, registry contract and start block go with that chain, and neither the window nor the command line changes them. Later, "Add network" in Settings > Network adds a chain (OP Mainnet or Base preset, or a custom chain whose two contracts pass the check), the home's covenant, judge document, rosters and cards are carried over (venues and tokens not found on the new chain are filled in by the judge seat while adding, or later with "Add to …" on the covenant page), and from then on every chain is read and published together; an added network cannot be removed, and a home in test mode can add custom chains only. One machine can hold homes on different chains, each of its own identity.

Each preset network comes with four public nodes from different providers, whose answers are checked against each other when the chain is read; the reading says "N nodes agree" or "Only 1 node responded; no cross-check". Ethereum mainnet, Sepolia, OP Mainnet and Base each also come with a log index node: logs are asked of it first, and what it gives is used as given: when a record went on chain is its word alone, while what an entry says is still proved by its hash and signatures, and amounts and seats are still read from the contracts. Without one, or when it does not answer, the nodes read the logs. Settings > Network adds and removes RPC nodes and log index nodes one by one, turns on "REST API mode" to add services such as Etherscan (V2 API) and Blockscout, sets "Most requests per node" (1 to 1000, 256 by default), and sets the proxy (follow the system proxy, auto-configuration scripts included; no proxy; or a custom proxy: HTTP, HTTPS, SOCKS5, SOCKS4).

On Ethereum mainnet, publishing and anchoring pay gas in real ETH; to try the desk first, make the home with "Test mode" on (Sepolia). Each seat that sends transactions needs a little gas.

## Install

0.1.6 comes as installers for macOS, Linux and Windows, as command line packages for Linux servers, and as a zip for Windows. Every package carries the third-party licences (on macOS in `Galeed.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`, on Linux in `/usr/share/doc/galeed-desk/THIRD-PARTY-LICENSES.txt`, on Windows in the install folder or the unpacked folder); in the app they are under Settings > About.

**macOS.** Install `Galeed.app` from the `.dmg` (drag it to Applications), or with the `.pkg` installer (which puts the app in `/Applications` and the command line at `/usr/local/bin/galeed`). The app is self-signed and not notarized by Apple. Files downloaded in a browser carry macOS's quarantine flag, and macOS refuses to open them; on recent macOS, "Open Anyway" in System Settings > Privacy & Security does not always work either. Check the SHA-256 with `shasum -a 256 <file>` first, then remove the quarantine flag in Terminal:

- With the dmg: before opening the dmg, run the command below, then open the dmg and drag `Galeed.app` to Applications:

  ```
  xattr -d com.apple.quarantine ~/Downloads/GALEED-0.1.6-macos-arm64.dmg
  ```

  If you have already dragged the app in, run this instead:

  ```
  xattr -dr com.apple.quarantine /Applications/Galeed.app
  ```

- With the pkg: run the command below, then double-click the pkg to install:

  ```
  xattr -d com.apple.quarantine ~/Downloads/GALEED-0.1.6-macos-arm64.pkg
  ```

Change the paths to wherever you downloaded the files.

macOS 11 or later is required. The command line is at `Galeed.app/Contents/MacOS/galeed`. Installed with the pkg, `galeed` works in a terminal right away; installed from the dmg, drag the app to Applications first, then turn on "Enable the galeed command" in the app's Settings > Command line and AI control (it places a link in `/usr/local/bin` pointing at the command line inside the app bundle, and when needed macOS shows its own administrator password dialog), and `galeed` works in a terminal; an app run straight from the dmg cannot do this. Local data is in `~/.galeed-desk.d/`.

**Linux.** On x86_64, use the `.deb` or the AppImage. The `.deb` is for Debian, Ubuntu and their derivatives: `sudo apt install ./galeed-desk_0.1.6_amd64.deb` installs the window program `galeed-desk` (also in the applications menu) and the command line `galeed` in `/usr/bin`, so `galeed` works in a terminal right after installing. The AppImage needs no installation: after `chmod +x GALEED-0.1.6-x86_64.AppImage`, run it and it opens the window program; the command line inside is not exposed, and "Enable the galeed command" and "Connect an AI app" are not available in an AppImage, so install the `.deb` for the command line; on a system without FUSE, run it with `--appimage-extract-and-run`. Both need glibc 2.31 or later (Ubuntu 20.04, Debian 11 and later); the packages are not signed, so check them with `sha256sum <file>` first. File dialogs go through the desktop portal, so install `xdg-desktop-portal` and a backend such as `xdg-desktop-portal-gtk` (the `.deb` recommends both); without a portal, drag files into the window instead. Only on GNOME with XWayland turned off do drops not reach the window; use the file dialog there. Local data is in `~/.galeed-desk.d/`.

**Linux servers.** On a machine without a desktop, x86_64 or aarch64, use `galeed-0.1.6-linux-<arch>-musl.tar.gz`: the command line `galeed` alone, statically linked and needing no system library; check it with `sha256sum <file>` first. Unpack it with `tar xzf galeed-0.1.6-linux-x86_64-musl.tar.gz` and put `galeed-0.1.6-linux-x86_64-musl/galeed` on your `PATH` (for example `sudo install -m 755 galeed-0.1.6-linux-x86_64-musl/galeed /usr/local/bin/`). Make the key store with `galeed vault-init` first; the verbs after it open it with `--passcode-file` (see "A machine with no window" in the user manual). `galeed mcp` connects an AI app.

Linux can also use Nix (from 0.1.5 on; x86_64 and aarch64, with flakes enabled), which builds from source: `nix profile install github:kaptonia/galeed/v0.1.6` installs the window program `galeed-desk` and the command line `galeed`; `nix run github:kaptonia/galeed/v0.1.6` opens the window without installing.

**Windows.** On x86_64 Windows 10 or 11, use the installer `GALEED-0.1.6-windows-x86_64.msi` or `GALEED-0.1.6-windows-x86_64.zip`; check the SHA-256 first in PowerShell with `Get-FileHash <file> -Algorithm SHA256`. The programs and the installer are not signed: on first start Windows says "Windows protected your PC"; click "More info", then "Run anyway". On Windows 11 with Smart App Control on, unsigned programs are blocked outright and cannot be allowed one by one; turn Smart App Control off first in Windows Security › App & browser control › Smart App Control settings. The installer: double-click it and install for all users (into `Program Files\Galeed`, with administrator rights) or for yourself only; the Start menu then has "Galeed". On its "Additional Tasks" page, "Add to PATH" and "Create a desktop shortcut" are both checked by default. With Add to PATH, terminals opened afterwards run `galeed` by name and "Enable the galeed command" in the app shows "Provided by the installed package"; without it, the switch says the command is not on PATH and running the installer again adds it. To upgrade, install the new version; a lower version does not install over a higher one. Uninstall it in Settings › Apps. The zip: unpack it into any folder and double-click `galeed-desk.exe`; the command line is `galeed.exe` in the same folder (it runs in a terminal; double-clicked, it prints its usage and closes at once); no runtime to add. To upgrade, replace the folder with the new version's. It adds no Start menu entry or desktop shortcut. To type `galeed` in any terminal, turn on "Enable the galeed command" in the app's Settings > Command line and AI control, which adds the command line's folder to this user's `PATH` (no administrator rights needed). Local data is in `%LOCALAPPDATA%\galeed-desk\`; uninstalling or deleting the unpacked folder does not delete it.

The window program takes no arguments: started with any, it opens no window and only says why. To work with a file, open the window and drop the file on it.

The user manual is in [`docs/manual/`](docs/manual/): the part shared with the family ([中文](docs/manual/MANUAL-zh.md), [English](docs/manual/MANUAL-en.md)) and this desk's own part ([中文](docs/manual/DESK-zh.md), [English](docs/manual/DESK-en.md)).

What changed in each version is in [`CHANGELOG.en.md`](CHANGELOG.en.md).

The command line's output shapes, exit codes, refusal reasons and flags are in [`CLI-SCHEMA.md`](CLI-SCHEMA.md).

## Build from source

Rust 1.97.1 (pinned by `rust-toolchain.toml`; rustup picks it up), 2024 edition.

The same source builds on macOS, Linux and Windows. On Linux, install the build dependencies first (Debian / Ubuntu):

```
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 \
  libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev \
  xdg-desktop-portal xdg-desktop-portal-gtk
```

Then build:

```
cargo build --release
```

This produces two programs:

| Program | What it is |
|---|---|
| `target/release/app` | The desktop window (packaged as `Galeed.app` on macOS, installed as `galeed-desk` on Linux, `galeed-desk.exe` on Windows) |
| `target/release/galeed` | The command line |

The build also produces a few small programs: `gls` and `glf`, check entry points for the ledger store and the identity face; `chelek-extract`, which generates constants from the CHELEK standard contract's build artifacts; and the packaging tool `galeed-pack`.

A window built this way sends no system notifications; its alerts are written to `notify.log` in the data folder instead, or to the file the `GALEED_DESK_NOTIFY_FILE` environment variable names. The packaging scripts build with `--features app/system-notifier`, and alerts go out through the system's own notifications.

## Test

```
cargo test --workspace
```

CI runs the tests as release builds (`cargo test --workspace --locked --release`), the profile the shipped programs use (integer overflow checked).

## Packaging

| Script | Produces |
|---|---|
| `packaging/macos/build.sh [--identity NAME]` | `Galeed.app` in a `.dmg`, and a `.pkg` (macOS; without `--identity`, an ad-hoc signature) |
| `packaging/macos/build.sh --app-only` | Builds and lays out `dist/Galeed.app` only, not signed (macOS) |
| `packaging/macos/build.sh --from-app <Galeed.app> [--identity NAME]` | Signs an app laid out by the line above and packages it as `.dmg` and `.pkg`, without building again |
| `packaging/linux/build.sh` | A native build on Linux: on x86_64 a `.deb` and an AppImage; on aarch64 only the `.deb` (the AppImage step stops with an error, as no AppImage runtime is pinned for that architecture). Also needs `dpkg-deb` and `mksquashfs` |
| `packaging/linux/cross-build.sh` | The same Linux x86_64 packages, cross-built from another host with zig and `cargo-zigbuild` (glibc 2.31 or later) |
| `packaging/linux/build-server.sh [x86_64\|aarch64]` | The command line for servers: `galeed` statically linked, without a window, one `.tar.gz` per architecture, with `SHA256SUMS-server-linux.txt`. Needs zig, `cargo-zigbuild` and python3 |
| `packaging/linux/check-packages.sh [--start] [<folder>]` | Checks finished Linux packages: their sums, that they carry no path of the building machine, the AppImage's runtime and the glibc they need; with `--start` also installs and starts them (Linux x86_64) |
| `cargo run --release --locked -p galeed-pack -- windows --out dist` | The Windows x86_64 package folder: the window program, the command line, the licences, and the `.msi` installer made from that folder (built on Windows with the MSVC toolchain, the runtime linked in statically; the installer needs WiX 5.0.2 and its UI extension, or `--no-msi` lays out the folder alone; `.github/workflows/package-windows.yml` runs exactly this) |
| `cargo run --release --locked -p galeed-pack -- windows-check --dist dist --out check` | Installs, reinstalls, upgrades, refuses a downgrade of and removes the installer on this Windows machine, for the whole machine and for one user, and writes what it found to `check/windows-check.json` (it changes the machine; the packaging workflow runs it on a throwaway one) |

The macOS and Linux packages land in `dist/`, each with a `SHA256SUMS-<system>-<arch>.txt`; the Windows command lays out the folder `dist/GALEED-<version>-windows-x86_64/` and makes `dist/GALEED-<version>-windows-x86_64.msi` from it, with no zip and no checksum file (the zip on the release page is made from that folder). Every package carries the third-party notices (`THIRD-PARTY-LICENSES.txt`, generated from `Cargo.lock` for the target platform) and nothing of the build machine: no user name, owner, host or system version.

## Layout

| Path | Contents |
|---|---|
| `crates/galeed` | The core of the `galeed/1` ledger law: entries, canonical bytes, signatures, audit, and the family literals |
| `crates/galeed-papers` | `galeed.papers/1`: dispatch notes, exit passes, reports, refusal records and the door's verdict |
| `crates/galeed-roster` | `galeed.roster/1`: rosters, succession and the succession book, judge documents and guild covenants, guild pointers and quotes |
| `crates/galeed-payout` | `galeed.payout/1`: referral declarations, client notes, dues declarations and a broker's consent, how a declaration is replaced, where a seat's fees go and the verdict on it |
| `crates/galeed-read` | The payout verification library for a web page: it opens no connection, names what to fetch for the page to fetch, and verifies with the same code as the desktop |
| `crates/galeed-venue` | The single adapter for `galeed.venue/1`: a venue's views and calls, standard-item discovery, deployments recognized by codeHash |
| `crates/galeed-evidence` | `courtevidence/2`: evidence manifests and their digest (either spec literal), the post-quantum hybrid receiving key, choosing the receiving key, age encryption |
| `crates/galeed-face` | The identity face: names, face shapes and key consent (built on the bundled ZIKARON core) |
| `crates/galeed-store` | On-disk storage of the ledger |
| `crates/galeed-net` | Transport: one HTTP/HTTPS exchange with a node or a REST API, proxies and proxy auto-configuration scripts, carried by the ZIKARON transport in the bundled snapshot (TLS configured there alone) |
| `crates/galeed-chain` | Chain access: JSON-RPC and REST APIs, reads agreed across nodes, log scans, transactions and receipts |
| `crates/galeed-scan` | Scanning: anchors scanned by basis, verdicts, replay, node consistency |
| `crates/galeed-anchor` | The registry contract's client and anchors, judgment proof kits, codeHash checks |
| `crates/galeed-send` | Sending: the exit gate, pending batches, sending and waiting for receipts |
| `crates/galeed-ethbridge` | Depositing and withdrawing ETH between Ethereum mainnet and its L2s over the official bridges |
| `crates/galeed-casepost` | Signed messages and files between the parties and the judges of one case, over relays and file servers |
| `crates/galeed-addrbook` | The address book: how addresses and their names are kept, read and changed |
| `crates/galeed-together` | Reading several chains at once, answers by chain |
| `crates/galeed-seal` | The sealing layer shared by the app and the command line: sealed local files, the key store, the command line's credential, handovers and the writer lock |
| `crates/galeed-glue` | Conventions shared by the app and the command line: the local door, single-file packs, ledger mirrors |
| `crates/galeed-os` | What differs by operating system: system randomness, owner-only files, durable writes, system proxy settings, where the machine folder lives, "Enable the galeed command", the local door between the app and the command line |
| `crates/galeed-cli` | The verbs, flags, answer shapes and MCP service of the `galeed` command line |
| `crates/galeed-pack` | Packaging: the third-party notice generator, the steps that keep build-machine details out of packages, building and laying out the Windows package, the Windows installer and its install check, checking the AppImage runtime |
| `crates/galeed-ui` | Component library and look |
| `crates/app` | The desktop app `app` and the command-line program `galeed`: the three seats' pages, the key store and local data, settings |
| `vendor/zikaron-crates` | A frozen snapshot of five ZIKARON crates, its core and its chain layer: the identity face, record kits and every chain read are built on them |
| `base/docs/` | The law texts the product implements |
| `base/galeed-core/contracts/src/` | Solidity source of the registry contract `GaleedRegistry`, the succession book `GaleedSuccessionBook` and the public split contract `GaleedSplit` |
| `packaging/` | macOS and Linux packaging scripts and icons |
| `docs/manual/` | The user manual, in Chinese and English, each in a part shared with the family and this desk's own part |
| `FAMILY.md`, `family-components.json` | Components shared with the sibling apps ZIKARON and ERAVON, and their versions |
| `FAMILY-LITERALS.md` | The family literals register: addresses, code hashes, signing domains, read in at compile time |
| `settings.template.json` | The template of a seat's settings |

No build depends on `base/` by path.

## The law

| Law | File |
|---|---|
| `galeed/1` (the ledger law: entries, canonical bytes, signatures, audit, anchors) | `base/docs/galeed-v1.md` |
| `galeed.papers/1` (dispatch notes, exit passes, reports, refusal records, and the door's verdict) | `base/docs/galeed-papers-v1.md` |
| `galeed.roster/1`, `galeed.guildcard/1`, `galeed.judge/1`, `galeed.guildamanah/1` and the succession book (the registry law: rosters, cards, judge documents, guild covenants, succession) | `base/docs/galeed-roster-v1.md` |
| `galeed.venue/1` (the venue interface) | `base/docs/galeed-venue-v1.md` |
| `galeed.payout/1` (the payout law: a broker's share and a guild's dues declared and checked, and the public split contract) | `base/docs/galeed-payout-v1.md` |
| `courtevidence/1`, `courtevidence/2` (evidence manifests and receiving keys) | `base/docs/courtevidence-v1.md`, `base/docs/courtevidence-v2.md` |

## License

The specification texts, standard contracts, conformance corpora and reference implementations under `base/`, wherever the copyright in them belongs to Kaptonia, are dedicated to the public domain: the copyright holder, Kaptonia, waives all copyright and related rights in them under CC0 1.0, see [`LICENSE-CC0`](LICENSE-CC0). The waiver applies whatever license line a file there carries. Third-party material there is not covered and keeps its own license: `base/contracts/lib/forge-std` (the Foundry test library). Code and documents outside `base/` are under the MIT license, see [`LICENSE`](LICENSE).

The bundled fonts keep their own licences: Inter and JetBrains Mono (SIL Open Font License 1.1, `crates/galeed-ui/fonts/OFL-Inter.txt`, `OFL-JetBrainsMono.txt`) and Noto Sans SC (SIL Open Font License 1.1, `OFL-NotoSansSC.txt`, embedded on systems other than macOS). The BIP-39 English word list (`crates/galeed/src/bip39-english.txt`, from the BIP-39 specification, MIT) keeps its own license. The full licence texts of the Rust dependencies and other third-party components come with every package, and are listed in the app's Settings > About too.
