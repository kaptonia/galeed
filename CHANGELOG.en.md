# Changelog

[中文](CHANGELOG.md) | English

## 0.1.0

The first public release of Galeed, the judge's desk of the Galeed family. One desktop app on your own machine holds three seats, a judge, a guild and a verifier, each with its own key and its own signed, append-only ledger, anchored to the registry contract on an Ethereum chain. A judge publishes a covenant, rules on cases at the venues it declares and dispatches verifiers; a guild publishes the roster of its judges and engages panels for venues; a verifier issues exit passes and reports. Whoever is handed these can check them against the chain themselves, on any machine, with no server or account in between. One package knows Ethereum mainnet and the Sepolia testnet, and each home is made on one of them; the `galeed` command line comes with it, with packages for macOS, Linux and Windows.

### Judge

- **Covenant**: edited as a draft, shown by "Preview full text" as it will read, and published as an `amanah` entry. The tabs are "Acceptance", "Venue", "Fees", "Data and actions", "Text", "Reconciliation" and "Publish". Venues are declared with "Add address item" or "Add standard item"; under fees, the ruling and offer windows are given in days, hours and minutes, "Same fees for all venues" applies one quote to all, and "If the judge does not rule in time" is one of two ("First rung", "Last rung").
- **Publishing**: "Publish version N" runs four steps on one confirmation: create the version, anchor, build the judge document, publish the judge document to the registry contract; a step that fails stops there, and pressing again goes on from that step. After a key change, or when the card changed, "Publish the judge document again" sends it once more from the current key, the covenant version unchanged.
- **Text editor** (shared by covenants and rulings): keeps Markdown and shows it typeset; "Import text…" takes UTF-8 files only; the text's SHA-256 is in the details; clause templates are kept by category.
- **Cases**: cases filed at the covenant's venues are read from the chain, sorted into open, in-progress and closed, and searchable by party, address or case ID and by anchoring date. A case under the ERAVON standard lists its five parties by role; the "Leave case" card works out the split from the frozen quote and the stage the case is at.
- **Verdicts**: the cases awaiting your ruling and their submissions are listed one by one; among the checks before signing, only a few block it and the rest only warn; the ruling is written into the ledger as a `judgment` entry. An evidence pack carrying ciphertext gets the "Sealed evidence" card, which opens it with this seat's receiving identity, files it into the dossier under the manifest's names and checks it item by item against the manifest.
- **Dispatch**: "Draft dispatch" on the page of a case in dispute: choose or type the verifier (a party to the case cannot be signed for), import the procedure table the verifier exported, set the deadline; with no verifier in the covenant, one can be taken from a guild's directory. Once signed, export the dispatch note and the audit input for the verifier; the case's signed dispatch notes are listed one by one with their state, and clicking one not yet on chain goes on from it.
- **Guilds**: the guilds whose roster names you; joining a guild; following a guild's newer version when this seat's track falls behind; guild income by case.
- **Tools**: "Verifier" invites verifiers, writes the bench and checks returned reports; "Dossier archive" keeps each case's dossier with its retention rules and destruction record; "Broker" publishes share declarations, adds clients, replaces declarations, and checks a case's payout against its publisher.
- **Wallet**: withdraw each venue's fees, or all at once; the payout wallet is set per venue and settlement token and registered with the first withdrawal; withdrawal reminders. A row covered by a broker or dues declaration pays only to the declared address, and "Register declared cases automatically" is on out of the box; a row that cannot be determined is marked with why and cannot be withdrawn. After a seat is handed on, a balance left on the old key can be moved out or left.
- **Case intake**: Settings > Identity key reads whether the registry has the judge taking cases or not, and pauses or resumes intake in one step.

### Guild

- **Roster**: add judges, read each member's ledger from the chain, publish the "Guild card" on its own, and look up a guild card by address (an address from before a key change is recognized too). The roster is edited as a draft and published with "Publish roster" only after its build check passes; "View changes" lists who is removed, with the complaint and the reason; a roster the same as the one on chain is not sent. "History" compares two versions.
- **Covenant**: published to the registry contract as a `galeed.guildamanah/1` document, the whole text public on chain; the "Publish" tab compares the draft with the covenant the registry carries. "Acceptance" sets how a drawn judge takes a case: "Accept on draw", "Offer first" or "After draw".
- **Panels**: the judges available are read by the engagement's own judgment, those left off said with why; "Engage" a panel for an address item or a standard item, refused while the guild has published no covenant; "Deploy router" deploys a standard router with the guild's key (the rule table optional; without one, any member, drawn evenly).
- **Guild status**: the guild pointer, use counts and standing; after "Change guild address", the roster, card and covenant are published again from the new address.
- **Review**: "Member record" lists each judge's ledger audit, overdue rulings, days without a record, resignations in dispute, lapses and case count, the ledger audit running in the background; "Admission" runs a quick check first, then the ledger audit and the review; "Complaints" takes only a party's signed `eravon.complaint/1` file and checks its signature, seat and party against the chain; "Key changes" lists roster addresses whose key changed.
- **Tools**: "Verifier" adds the verifier ledger, importing dispatch notes and reports, and recording claims; "Seat report"; "Broker" declarations and client notes are documents the guild publishes to the registry from its own address; "Dues" publishes and stops dues declarations and lists each seat's registration with its verdict.
- **Settings**: "Automatic audit" (off by default); a "Proof kits folder" whose packs supply the proof for an anchor without asking the nodes; "Company mode", for a guild address that is a CHELEK company, writes the five calls that must come from the guild address (roster, standing, address change, engagement, covenant) as proposals for the company to send.

### Verifier

- **Tasks**: "Inbox" lists the tasks dispatched to you; "Import dispatch note" says why when a note does not read; "Judge's ledger" takes the audit input a judge handed you or the judge's archive, which is audited on the spot. An abandoned task is exported for the judge as a withdrawal report in one file with its dispatch note.
- **Refusal records**: "New refusal record", signed on the spot; the dispatch note, pass and record exported together for the judge; checking a refusal record item by item against the paper check, the dispatch note, the pass and their pairing.
- **Exit pass**: issued as a PDF with its code.
- **Reports**: "Write report" chooses the task, takes the report and signs it; each evidence file is sealed to the judge's receiving key: the one current key picked from the judge's ledger, or one you choose among several, and with no receiving binding no evidence goes. A report whose commitment by this seat is already on chain shows "Report on chain" with its block.
- **My procedures**: "New procedure" takes the text and the required items, and saving gives that version's hash.
- **Subscriptions**: the guilds served ("Confirm on chain" reads the list from the chain), receiving invitations, and citations.
- **Check a pass** (on all three seats, and on the passcode gate and the first-run wizard): needs no identity, key store or passcode and reads no data folder. Paste the text starting with `galeed-pass:` or drop a pass PDF or image; the judge's address is typed in or read from a contract file, never taken from the pass. Each check reads passed, failed or not found, and a partial verdict is never green; with several nodes listed and the judge's ledger readable from only one, the first check gives no verdict, and checking again goes by that one node. The command line's `papers-door` does the same.

### Ledger and anchoring

- Each seat has one ledger, whose first entry, `genesis`, is its only root; the entry types of the `galeed/1` law are `genesis`, `amanah`, `judgment`, `resignation`, `annotation`, `succession` and `keybinding`.
- New entries wait in the pending queue; "Put all on chain" sends them to the registry contract in one transaction, after a confirmation card that states the fee; "Auto put on chain" is off by default. Anything written to the ledger or put on chain is written only by the solid red key on a confirmation card.
- **Ledger check**: self-audit at the interval set in Settings > Notifications (empty or 0 means by hand only); a broken chain makes the ledger read-only and points to recovery. The receiving binding writes this seat's receiving key into the ledger and anchors it; the audit input is exported for verifiers.
- **Judgment proof kits**: when a ruling goes on chain through its venue the desktop keeps its proof kit, so the ledger still shows it on chain when offline or once nodes no longer give old receipts; a kit not kept then is fetched from the carrying transaction with "Take them now" (`kits-keep` on the command line).
- **Reading the chain**: anchors are asked for only from the addresses this ledger involves, and every one that comes back is checked on this machine; a node refusing a wide range is asked again in pieces, at most "Most questions per node" questions per read; anchors confirmed by several nodes are kept, and the next read asks only for later blocks; "Check everything again" clears them and asks anew.
- **Leaving this machine**: exports and sends that take ledger facts off this machine read the chain again first and go ahead only when the ledger holds every anchor on chain.
- **Handing a ledger over**: "Hand over the ledger" writes the whole ledger as one handoff file (`.glhand`), and this place stops writing; "Take over a ledger" takes only a file that follows on. The command line's `hand-over` and `take-over` do the same, between a command line's plain ledger folder and the desktop's data folder, in either direction.
- **Archives** (judge, verifier): "Export archive" holds this seat's ledger records and no keys; "Restore from archive" runs four steps, each with its light: check the format version, verify entry by entry, reconcile with the chain, audit again; "Import an old ledger" verifies every entry again and takes in only those that pass.
- **Adopting**: "Adopt in place" takes over an existing ledger folder, verifying every entry again.
- **One writer**: only one window writes a data folder, and one opened later can only read; a data folder on a synced or removable drive that another machine is writing is read-only here, and "Write from this machine" takes it over.

### Identity, keys and security

- **First-run wizard**: six steps: set the passcode, choose the seat (and the network with it), create the identity (generate a recovery phrase, import a key, or restore a whole-machine backup), open the seat, add gas, back up the whole machine; each step counts as done by the actual state. Another seat is opened by clicking it in the sidebar, in a two-step "Opening a seat".
- **Identities**: a recovery-phrase identity is derived from 12 words, one key per seat, the three addresses different; a local-key identity is an imported private key or key file, filling only the seat chosen when it was imported. The first identity made on the machine is its primary identity, changeable in Settings > Identity key.
- **Passcode and locking**: 8 letters or digits, case-sensitive, and one too easy to guess is refused on the spot; after 5 wrong tries only recovery is left, the count kept on disk; auto-lock is on out of the box, idle times 1, 5, 15, 30 or 60 minutes, 15 by default. The app neither reads nor writes the system keychain.
- **Recovery**: a forgotten passcode is reset only by the primary identity's recovery phrase or a key file it exported, or by restoring a whole-machine backup at the passcode gate. A key store with a passcode but no identity yet can be reset; a key store that cannot be read can have the local data moved aside to start again, with not one byte deleted.
- **Imported identities**: read-only at first, checked automatically against this key's anchors on chain, and writable once every one of them is in the ledger; when the chain holds anchors the ledger lacks, the ledger is retrieved from a whole-machine backup or another machine.
- **Key changes**: "Rotate signing key"; the new key must be another key of the seat's own. An old key whose record has been handed on is retired: it signs no more ledger entries and takes no more venue actions.
- **Backups**: "Export key file" writes a standard keystore file and reads it back to check; the recovery phrase can be shown. A whole-machine backup holds every identity, key, local datum and setting on the machine, encrypted with XChaCha20-Poly1305 under a key derived from the backup password with scrypt (N=262144, r=8, p=1), named `galeed-backup-YYYY-MM-DD.galeed`, and opened again after writing to check; "View backup" opens one read-only.
- **Local encryption**: ledger entries, settings, the pending queue, the identity register and checked facts are encrypted with the local data key derived from the master key (XChaCha20-Poly1305), none readable while locked; file names come from this machine's key, so someone holding the disk cannot tell which entries it keeps. A file that cannot be opened is never overwritten and is left as it is.
- **Deleting an identity**: the primary identity cannot be deleted directly, nor an identity never backed up; deleting removes the keys and the identity record, and the data folder stays.

### Networks

- **Two chains**: Ethereum mainnet and Sepolia, both known to the one package. Each home is made on one and stays on it; the chain ID, registry contract and start block go with that chain and neither the window nor the command line changes them; only the nodes can change.
- **Nodes**: each network comes with two public nodes from different providers, and a reading says how many agreed; Settings > Network adds and removes RPC nodes one by one; https nodes have their certificate and host name checked every time, and an access key in a node address never appears in any notice, detail or log.
- **REST API mode**: Etherscan (V2 API), Blockscout and services that answer the Etherscan way, each counted as a node like an RPC node; their keys are kept in the encrypted machine settings or given by the key file `GALEED_REST_KEYS` names.
- **Most questions per node**: 1 to 1000, 256 by default; the command line and AI apps read the same number.
- **Proxy**: follow the system proxy (auto-configuration scripts included, run in an isolated JavaScript engine that never sees a node's path), no proxy, or a custom proxy (HTTP, HTTPS, SOCKS5, SOCKS4, with a user name and password if needed, the password kept in the encrypted machine settings). Nodes on this machine never go through a proxy, and private and link-local addresses never go through a custom one.

### Command line and AI apps

- **The `galeed` command line**: one verb per action, standard output one canonical JSON value; on misuse nothing is written to standard output, and standard error names an argument only by its position and length, so a private key or a node address with an access key is never echoed. Exit codes 0 to 4 each mean one thing, and a failed chain read is no answer (4), never "the answer is no" (1).
- **Through the desktop**: with `--home`, the running, unlocked desktop does the verb through its local door (a socket file readable by its owner only on macOS and Linux, a named pipe only this user reaches on Windows); the command line holds no key and needs no passcode, and an action that asks for the passcode is done on the desktop only.
- **With a credential**: with "With a credential" on in Settings > Command line and AI control and a validity set (a minute to a year, or not expiring), the command line writes the sealed data and sends the pending queue itself; each program brings its own program key (`GALEED_DESK_CLI_PASS`), deleted one by one; a change of master key voids the credential.
- **Putting on chain from the command line**: "Send automatically" sends at once; "Queue only" leaves the entries in the pending queue for you to send from the desktop (`E_QUEUED`, exit code 3).
- **The network goes with the home**: another network, chain ID, registry contract or start block is refused (`network-fixed`) with not one byte written.
- **AI apps**: `galeed mcp` offers these verbs through the Model Context Protocol (MCP); each tool call is one verb of the command line, its answer the same bytes and exit code; `init`, keys, passcodes and backups, the desktop's own settings and switches, key changes and handovers, fee-bumped resends and dossier destruction are not offered, and no tool takes a private key. "Connect an AI app" copies the configuration in one step, adding a program key with it while "With a credential" is on.
- **Enable the galeed command**: one switch puts the command line installed with the app on the terminal's path (a link in `/usr/local/bin` on macOS, a link in `~/.local/bin` on Linux, the folder added to this user's `PATH` on Windows).
- **Guild-track counts and payout checks**: `guild-dues` and `roster-dues` read and count as the desktop does; `payout-verify` needs no data folder, and works out a payout's destination on any machine from the nodes, the publisher and the contract address alone.

### Interface

- Two interface languages, 中文 and English, switchable from the first step of the first-run wizard; the time zone follows the system or is UTC; the look is light, dark or follows the system.
- The top of the sidebar holds the identity badge and the seat switch ("Judge" | "Guild" | "Verifier"); its foot holds Settings, Lock and the status line, whose icon at the right end is "Sync". Shortcuts ⌘1 to ⌘6, ⌘[ / ⌘], ⌘, and ⌘L (Ctrl on Linux and Windows). On macOS the menu bar follows the app's language.
- A file dropped anywhere on the window goes by its content to the page it belongs to: an evidence pack, a dispatch note, a subscription invitation, a report file, a pass or a whole-machine backup.
- "Alerts" lists what the current seat needs you to handle, each row with the way to handle it; the packaged desk sends them as system notifications.
- Settings > About: the setup check, running the wizard again, the self-check, and the third-party licences of the components this platform's build actually uses.
- The judge and the verifier can name, in Settings > ZIKARON, the ZIKARON machine folder record packs are read from.

### Platforms

- macOS 11 or later, Apple silicon: `.dmg` and `.pkg`.
- Linux x86_64, glibc 2.31 or later: `.deb` and AppImage.
- Windows 10 and 11, x86_64: a zip, unpack and run, the runtime linked in statically.
- Every package carries the third-party licences. The macOS app is self-signed and not notarized by Apple, and the Linux and Windows packages are not signed; see "Install" in the README for what to do when installing.

### Known limits

- Only Ethereum mainnet and Sepolia, no L2; a home does not change chains once made.
- The command line does not make the key store, change or recover the passcode or restore a whole-machine backup, and does not change auto-lock, the refresh interval, the language or the appearance; these are done in the window only.
- In an AppImage the command line is not exposed, and "Enable the galeed command" and "Connect an AI app" are not available; run straight from the dmg, these two wait until the app is dragged to Applications.
- A window built from source sends no system notifications and writes its alerts to `notify.log` in the data folder.
- A guild in company mode cannot publish on the "Broker" and "Dues" pages.
- The broker's consent transaction given when replacing a declaration is neither read nor checked by Galeed.
- On GNOME with XWayland turned off, drops do not reach the window; use the file dialog. On Windows, a drop zone that takes a file or a folder opens a dialog that picks files only; drag folders in.
- On Windows no Start menu entry or desktop shortcut is added.
