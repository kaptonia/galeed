# Galeed User Manual

Galeed is a desktop application for your own machine. It keeps the judge's desk of the GALEED family: a judge writes a covenant and rulings into an append-only ledger and anchors that ledger on Ethereum; a guild publishes the roster of its judges; a verifier carries out the tasks a judge dispatches and signs passes and reports. Anyone can check what they were handed, on any machine.

This manual describes version 0.1.6. Words that appear in the interface are quoted exactly as the window shows them. What is this desk's own (its concepts, its one package and a ledger root chain per home, its three seats and their pages, its notifications and its own settings) is in [this desk's own part](DESK-en.md), under the same section numbers.

---

## 1 · Concepts

This desk's concepts (its three seats, its ledger and entries, venues and cases, its papers) are in section 1 of [this desk's own part](DESK-en.md).

---

## 2 · Installation

Version 0.1.6 comes as packages for macOS with Apple silicon, x86_64 Linux and x86_64 Windows, and as a zip for x86_64 Windows. Every package carries this app's licence (`LICENSE-NOTICE`, `LICENSE`, `LICENSE-CC0`) and the third-party licences (`THIRD-PARTY-LICENSES.txt`): on macOS in `Galeed.app/Contents/Resources/`, on Linux in `/usr/share/doc/galeed-desk/`, on Windows in the install folder or the unpacked folder; in the app they are under Settings › About. Linux servers have two more packages (x86_64 and aarch64, the command line statically linked and without the window), with `SHA256SUMS-server-linux.txt`.

**One package, a ledger root chain per home.** This product ships one package; see section 2 of [this desk's own part](DESK-en.md#2--installation-one-package-a-ledger-root-chain-per-home). Each home is made on a chain chosen when it is made, its ledger root chain (Ethereum mainnet, Sepolia in test mode, or a custom network whose registry and succession book pass the check; see Appendix A), and stays on it; the chain id, the registry contract and the start block go with the chain and cannot be changed; what can change is which nodes the home connects to, and more networks can be added (11.4).

**macOS**

- `GALEED-0.1.6-macos-arm64.dmg`: open it and drag `Galeed.app` to Applications. The `galeed` command line is inside the app bundle at `Galeed.app/Contents/MacOS/galeed`; to type `galeed` in a terminal, turn on "Enable the galeed command" in Settings > Command line and AI control (see "Command line and AI control"): it places a link in `/usr/local/bin` pointing at the command line inside the app bundle, and when needed macOS shows its own administrator password dialog. An app run straight from the dmg cannot do this and says "Move the app to the Applications folder first".
- `GALEED-0.1.6-macos-arm64.pkg`: an installer that puts the app in `/Applications` and the command line at `/usr/local/bin/galeed`, so `galeed` works in a terminal right after installing and "Enable the galeed command" is not needed (with the pkg's command line already in that place, the switch shows "Taken by another install").
- macOS 11 or later is required.
- The app is signed with a self-signed certificate (Kaptonia) and is not notarized by Apple. Files downloaded in a browser carry macOS's quarantine flag, and macOS refuses to open them; on recent macOS, "Open Anyway" in System Settings › Privacy & Security does not always work either. Check the SHA-256 with `shasum -a 256 <file>` first, then remove the quarantine flag in Terminal:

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

**Linux**

- `galeed-desk_0.1.6_amd64.deb`: for Debian, Ubuntu and their derivatives. Install it with `sudo apt install ./galeed-desk_0.1.6_amd64.deb`; the window program is `galeed-desk` (also in the applications menu) and the command line is `galeed`, both in `/usr/bin`, so `galeed` works in a terminal right after installing ("Enable the galeed command" in Settings > Command line and AI control shows "Provided by the installed package").
- `GALEED-0.1.6-x86_64.AppImage`: no installation; make it executable with `chmod +x` and run it. Running it opens the window program; the `galeed` command line inside is not exposed, and "Enable the galeed command" is not available in an AppImage ("Not supported for this install"), so install the `.deb` for the command line. It uses FUSE; on a system without FUSE, run it with `--appimage-extract-and-run`.
- Both need glibc 2.31 or later (Ubuntu 20.04, Debian 11 and later). The packages are not signed; check the SHA-256 with `sha256sum <file>` first.
- Nix (from 0.1.5 on; x86_64 and aarch64, with flakes enabled): `nix profile install github:kaptonia/galeed/v0.1.6` builds from source and installs `galeed-desk` and `galeed`; `nix run github:kaptonia/galeed/v0.1.6` opens the window without installing.
- In an app built from source, "Enable the galeed command" places a link named `galeed` in `~/.local/bin`, which must be on your `PATH`. On x86_64 Linux, `packaging/linux/build.sh` makes a `.deb` and an AppImage; on aarch64 it makes only the `.deb`, and the AppImage step stops with an error because no AppImage runtime is pinned for that architecture.
- File dialogs go through the desktop portal, so install `xdg-desktop-portal` and a backend such as `xdg-desktop-portal-gtk`. Without a portal, clicking to choose a file says "The system file dialog can't open on this machine."; drag the file into the window instead.
- In a Wayland session (KDE, sway, Hyprland, niri and others, niri with xwayland-satellite included) the window runs on Wayland and takes the files and folders dragged onto it itself; on GNOME with XWayland the window runs on X11 and paste and drag and drop work as usual; an X11 session works as usual. Only on GNOME with XWayland turned off does paste work while drops do not reach the window; use the file dialog there.
- The file dialog picks one kind at a time, so a drop zone that takes either a file or a folder (such as New record) first asks which to choose.

**Windows**

- `GALEED-0.1.6-windows-x86_64.zip`: for Windows 10 and 11 on x86_64. Nothing to install: unpack it into any folder and double-click `galeed-desk.exe`; the command line is `galeed.exe` in the same folder. The programs carry their own runtime; nothing else is needed.
- `GALEED-0.1.6-windows-x86_64.msi`: an installer for the same two programs. Double-click it and install for all users of this machine (into `Program Files\Galeed`, with administrator rights) or for yourself only (into `%LOCALAPPDATA%\Apps\Galeed`, without administrator rights); the Start menu then has "Galeed". The installer wizard is in English or Simplified Chinese, by the system's language. After accepting the licence, click "Next", or "Advanced" first to choose who it is for and, when installing for all users, where it goes; both lead to the "Additional Tasks" page, where "Install" starts. Its two checkboxes are checked by default and either can be cleared: "Add to PATH" lets terminals opened afterwards run `galeed` by name, and "Create a desktop shortcut" puts a "Galeed" shortcut on the desktop (the shared desktop when installed for all users). A silent install (`msiexec /i <installer> /qn`) installs both; add `ADD_TO_PATH=0` or `DESKTOP_SHORTCUT=0` to leave one out. To upgrade, install the new version; it replaces the old one and keeps both choices as they were. It does not install a lower version over a higher one. Uninstall it in Settings › Apps; that removes the programs, the Start menu entry, the desktop shortcut and the `PATH` entry, and leaves the machine data in `%LOCALAPPDATA%\galeed-desk\`.
- `galeed.exe` is a command line and runs in a terminal: in its folder, hold Shift, right-click an empty spot and choose "Open in Terminal" ("Open PowerShell window here" on Windows 10), then type `.\galeed.exe` with a verb and its flags. Double-clicked in Explorer, it opens a window, prints its usage and closes at once, which looks like a crash but is not one.
- Check the SHA-256 first in PowerShell with `Get-FileHash <file> -Algorithm SHA256`.
- The programs and the installer are not signed. On first start Windows says "Windows protected your PC"; click "More info", then "Run anyway"; installing for all users, the system asks once more and shows the publisher as unknown. On Windows 11 with Smart App Control on, unsigned programs are blocked outright: there is no "Run anyway" and no way to allow this one program, and the installer cannot install; to use it, first turn Smart App Control off in Windows Security › App & browser control › Smart App Control settings.
- To upgrade the zip, replace the folder with the new version's. Machine data is not in the unpacked folder but in `%LOCALAPPDATA%\galeed-desk\` (see Appendix B); deleting the unpacked folder does not delete it.
- The zip adds no Start menu entry or desktop shortcut. To type `galeed` in any terminal, turn on "Enable the galeed command" in Settings > Command line and AI control, which adds the command line's folder to this user's `PATH` (no administrator rights needed); terminals opened after that find `galeed`. If you move the unpacked folder elsewhere, the switch shows off; turn it on again to add the new place. Replacing the folder in place, as when upgrading, needs nothing.
- Moving from the zip to the installer: if you turned on "Enable the galeed command" in the old version, turn it off first, then quit, delete the unpacked folder and run the installer; the machine data is in `%LOCALAPPDATA%\galeed-desk\` either way, so nothing needs moving.
- On Windows, the file dialog picks one kind at a time, so a place that takes either a file or a folder first asks which to choose.

The window program takes no arguments: started with any, it opens no window and only says why. To work with a file, open the window and drop the file on it; for the command line, use `galeed`. If the window cannot open (usually the graphics driver does not support the graphics interface it needs, Metal on macOS and OpenGL on Windows and Linux, or it runs in a virtual machine or remote desktop without 3D acceleration), it says why as well; on Windows, started by double-clicking in Explorer, it says so in a system dialog.

---

## 3 · Getting set up

### Getting started

The wizard opens by itself when the app starts and something is missing: no passcode yet, no signing key, or the current seat is not opened yet (it has no ledger of its own). It opens at the first unfinished step.

The wizard fills the window: a column on the left carries "Getting started" and the app's name, with the six steps under them; the current step's card fills the right. A finished step has a check mark, and you can click back to finished steps and to steps before the current one. Whether a step is done depends on the actual state, not on having pressed "Next". Above the card a small line reads "Getting started · N/6", with the step's name under it.

| # | Step | Required? |
|---|---|---|
| 1 | Set a passcode | Required |
| 2 | Choose a seat | Required |
| 3 | Create an identity | Required |
| 4 | The judge seat: "Create the judge ledger"; the guild and verifier seats: "Open the guild seat", "Open the verifier seat" | May choose "Later" |
| 5 | Add gas | May choose "Later" |
| 6 | Whole-machine backup | May choose "Do it later" |

The network is chosen in the seat step; it is the home's ledger root chain and stays: the list has two rows, "Ethereum mainnet" and "Custom". "Custom" adds one page on "Next" to fill in the network and its nodes (the cells of OP Mainnet and of Base are preset in the segment), going on only once the registry and the succession book pass the check. Below the list a "Test mode" switch greys the rows out and makes the home on Sepolia, where only a custom chain can be added. The home uses the chain's public nodes (a custom network, the nodes filled in on its page); change them in Settings > Network, and add more networks there later (11.4).

Without a passcode, the wizard stays on step 1. With a passcode but no seat chosen, it stays on step 2. With a seat chosen but no identity, it stays on step 3.

**The keys at the card's foot**

- On the left: "Back", and "Later" on steps that may be skipped. On the last step this key reads "Do it later" and closes the wizard with the same message as "Finish".
- "Back" goes to the page before: from the check of the copied words to the same twelve words (the check boxes emptied), and from a step's first page to the step before.
- On the right: the step's own action key until the step is done (step 1 has none; filling the boxes submits), then "Next". The last step has "Finish", which shows "First run complete; remaining items are in Settings > About".
- A finished step reads "Done", with what it made on a row of its own, ready to copy: the identity's address, the ledger's place, the backup file.

**The column's foot.** "中文" | "English" switches the interface language from the first step on. The choice is kept on this machine and used on the passcode gate too (the gate does not switch it). Under it is "Exit setup" (Esc does the same).

**Leaving the wizard.** "Exit setup", or Esc, returns you to where you were before the wizard opened. It is there once this machine has a passcode and an identity: on the first start it appears as soon as both are set, and the same after a restart; before that there is nowhere to go back to. Leaving at step 4 keeps the identity and opens no seat: the seat's pages then say "This seat is not open yet: finish the wizard's "…" step" (the wizard's own step: "Create the judge ledger" for the judge, "Open the guild seat" for the guild, the verifier's opening step for the verifier; the guild and the verifier sign no ledger entries and are never sent to create one), and the banner's key opens the wizard at step 4; the judge's Ledger page also offers "Create the ledger". Finished steps stay finished. At the next start the wizard opens again only if the passcode or identity is still missing, or the current seat is not opened yet; for the other unfinished steps, use "Run wizard again" in Settings > About.

- If fresh recovery words have not been checked yet, it asks "Exit setup?" first: "Exit" discards the words and leaves; "Keep checking" or Esc stays in the wizard.
- While the passcode or the identity is still missing (on a true first run, both are), there is no way out and Esc does not leave.

**Other ways to open it**

| From | Opens at |
|---|---|
| "Run wizard again" in Settings > About | The first unfinished step; step 1 if all are done. Disabled while the current seat has no identity |
| "Set passcode" in Settings > Identity key | Step 1 |
| "Create the ledger" on the judge's Ledger page (while the judge seat has no ledger) | Step 4 |
| Clicking a seat not opened yet in the left column | "Opening a seat", two steps only (see section 3 of [this desk's own part](DESK-en.md)) |

Whenever there is no passcode yet, it opens at step 1.

#### Step 1 · Set a passcode

1. Type 8 letters or digits into the eight boxes. Case matters, and the characters show as dots.
2. When the row is full it reads "Enter it again" above the boxes; type it again. If both entries match, the passcode is set; if not, the row shakes and you start over.

- A passcode that is too simple is refused on the spot: eight identical characters, or digits that run in sequence or read as a date. The message is "Too simple. Choose another."
- Under the boxes: "8 letters or digits, case-sensitive." A forgotten passcode is recovered with the recovery phrase or a key file exported from the primary identity (see 5.3).
- "Check a pass" at the card's bottom left opens the pass check (it needs no passcode, identity or key store; see "Check a pass" in [this desk's own part](DESK-en.md)).

The passcode comes before the identity because keys are stored in a key store that the passcode opens. The app never reads or writes the system keychain; keys live only in its own key store.

#### Step 2 · Choose a seat

Three rows on the card, each with a line under it: "Judge", "Write a covenant and arbitrate in your own name"; "Guild", "Found a body of judges and write its shared covenant"; "Verifier", "Take dispatched tasks and investigate". Clicking a row moves the dot at its end to it; pressing "Next" makes the choice.

An identity still holds keys for all three seats (the recovery words derive three); what you choose here is the seat this machine opens first. Once the identity is made you are in that seat, and the wizard opens it and adds its gas; an imported key lands in that seat. The other two seats are opened when you need them, by clicking them in the left column (see "Opening the other seats" in [this desk's own part](DESK-en.md)).

#### Step 3 · Create an identity

You may first type a name in "Label" (optional, just for you to recognise it). Then click one of the card's three rows: "Generate recovery words", "Import an existing key" or "Restore from a whole-machine backup".

**Generate recovery words (a new identity)**

1. Click "Generate recovery words".
2. Make sure no one can see your screen, then click the cover ("Make sure no one can see your screen, then click to show"). The 12 words appear in three columns. While they show, "Hide recovery phrase" at the card's foot covers them again.
3. Write them down in order on paper and press "I have written them down". It only works after the words have been shown, and it covers them again.
4. Fill in the three words it asks for ("Word N") and press "Confirm and create". If they match, the identity is created.

**Import an existing key**: click "Import an existing key". See "Import key" under "Identity and keys". Imported here, it is the machine's first identity and becomes primary; a private key then exports its key file on the same form (the key file password twice and where to save it), and a forgotten passcode is recovered with that file.

An imported key may have written a ledger elsewhere, so it cannot write at first: once the identity is made, the app checks this key's records on chain against the ledger here. If the chain holds no record of this key (a new key, say) or every record is in the ledger, writing opens; if the chain holds records the ledger lacks, see "Fetching the ledger" under "Storage".

**Restore from a backup**: click "Restore from a whole-machine backup", choose a whole-machine backup file, enter the "Backup password" and press "Recover". Identities, keys, ledgers and settings all come back, re-encrypted under the passcode you just set, and the wizard closes.

The first identity created on a machine is its primary identity.

#### Step 4 · Open the seat

The judge seat is opened by creating its ledger: the page reads "Create the judge ledger", the ledger's first entry is its genesis, and with it the judge seat is "opened".

1. Describe what the ledger is for in "Ledger description" (optional).
2. Press "Create the judge ledger". A confirmation card shows "Ledger description" and "Cost" ("Free (local only)"), with the note that it cannot be changed once created. The ledger's location is under "Details".
3. Press it again on the card to write it.

A judge who already has a ledger folder (a new machine, a reinstall) clicks the card's "Adopt existing ledger folder" row: it opens a dialog with the default folder ("Choose folder" at the foot changes it) and "Adopt in place", the same adoption as "Adopt in place" under "Advanced options" in Settings > Local data. Once adopted, the step is done.

The guild and the verifier sign no ledger entry by law (only the judge's key signs entries), so these two seats have no ledger to create: the page reads "Open the guild seat" or "Open the verifier seat" and the card says "Opening this seat only lays its home on this machine; nothing is signed and nothing goes on chain." Its key opens a confirmation card ("Seat", "Cost" Free (local only), with the note "Once opened, the seat can be entered"); confirming opens the seat.

An identity imported in step 3 creates its ledger once it has been checked against the chain (see step 3).

#### Step 5 · Add gas

The card shows the "Key address" and the "Gas balance" beside a payment QR code ("Scan with a wallet to pay"); in a narrow window the code goes underneath.

1. Send a little ETH to this address from your wallet. You can select and copy the address.
2. Press "I have sent it". The wizard sends no transaction; it reads the balance on chain once. Above zero, the step is done and the wizard moves on. Still zero, it says "The chain does not show the transfer yet; press “I have sent it” again in a moment."

The balance is read on the ledger root chain's public nodes (a custom network, the nodes filled in when the home was made), or on the nodes you set in Settings > Network.

#### Step 6 · Whole-machine backup

The card's "Contents" row lists what the backup holds (identities, ledger entries, settings). One backup file restores everything; with only the recovery words, only data readable on chain comes back. "Do it later" skips the step.

Press "Export a whole-machine backup" and fill it in as described under "Backup and restore" in "Storage". Once the export succeeds, the step is done.

---

## 4 · The window and common controls

#### 4.1 Window layout

The sidebar is on the left and the page is on the right. Across the top of the page is the toolbar: back and forward arrows and the page title on the left, the page's own buttons and filters on the right. When an imported identity's chain holds records its ledger lacks, the toolbar of Home, of each sidebar page's own page and of the Settings home also shows an amber "read-only".

**The sidebar, top to bottom**

1. **Identity chip**: shows the current identity's name (with none, the address of the first seat it opened, written short) and its kind ("No identity yet" when there is none). Click it to open the identity menu:
   - The title "Switch identity" sits on top; under it each identity takes two lines: its name, then its kind, with "Primary" after the primary one and "In use" after the current one, which sits in a blue frame. Click another identity to switch to it and land on Home.
   - After the identities: "New identity", "Import key" and "Identity key" (the Identity key page in Settings).
2. **Seat switch**: the segmented control "Judge" | "Guild" | "Verifier". Switching replaces the whole sidebar with that seat's pages and lands on Home. A seat whose key the identity holds but that is not opened yet says "Not ready; click to set up" under the pointer; clicking it opens "Opening a seat", two steps.
3. **Pages**:

   | Judge | Guild | Verifier |
   |---|---|---|
   | Home | Home | Home |
   | Case | Guild | Tasks |
   | Verdicts | Ledger | Ledger |
   | Ledger | Covenant | Exit pass |
   | Covenant | Case | Reports |
   | Guild | Figures | Subscriptions |
   | Tools | Review | Notifications |
   | Wallet | Tools | |
   | Notifications | Notifications | |

   - The number next to "Notifications" counts the amber and red rows on the Notifications page.
   - Clicking the page you are already on takes it back to its list. Each page remembers where you left it.
4. **Bottom**:
   - "Settings".
   - "Lock", present only when a passcode is set.
   - The status line. The small icon at its right end is "Sync".

**The status line** shows the most pressing of these:

| Shows | Meaning |
|---|---|
| "In progress: …" | Background work you started is running, named by the action you pressed; with several at once it reads "In progress: … and others (N)". Click it to return to the page where it started |
| "Syncing…" | A sync is running |
| "Sync failed" | The last sync could not read the chain; any other read that fails says so in its own place and leaves this line as it is; the reason is on the Notifications page, the full message under "Details" there |
| "Last synced HH:MM" | When the chain was last read successfully, in the time zone of the settings |
| "Not synced yet" | The chain has not been read |

**Sync.** Click the sync icon at the right end of the status line to read the chain in the background for the current seat: the signing key's balance once, and the ledger check when the seat's ledger exists; the cases, declarations and lists the pages show are read again too.

When everything has come back, one summary toast appears. With no nodes set it says "No nodes configured · add them in Settings › Network"; when one of these reads is already running, it says "… is already running; request skipped", naming the action that is running.

**How the chain is read.**
- Only anchors sent by this ledger's own addresses (the keys that wrote in it) are asked for, not anyone else's; every one that comes back is still checked on this machine item by item. A range with no such address is not asked about.
- Each node is asked for the whole range in one question. When a node declines (a public node that takes 30,000 blocks a question says so), the same question is asked once more after a short pause; still declined, that node gives no answer to it, and the reading stands on the nodes that answered: with one left it is marked single-source, and the declining node is named with its own words. A read that then checks receipts and transactions with every node (self-audit, the exit gate, door checks) is not marked single-source because one node declined the logs, went past its asks or gave way while another read them; single source there goes by the facts the nodes answer. A node cut off or out of time still makes it single-source. When a node gives nothing for the receipt of a transaction the logs name, that node does not keep it; it is not taken as absent from the chain: another node's receipt is used, marked single-source when only one has it. When no node gives the receipt, the reading fails, names the network, the nodes and the transaction hash, and is made again at the next sync. When no node answered the whole range, each node that declined reads it in pieces on its own: refused, the question is halved and asked again; answered, the reading goes on at the width that answered; a later piece refused is halved again and the new width goes on. No number in a refusal's words is read. The first node to read the whole range stops the others, and its reading is used, marked single-source. Each node asks at most "Most requests per node" in Settings > Network per reading (256 by default): when the width it would need takes more questions than that, when it has asked that many, or when it cannot read on, that node gives way, never undoing what another node read; only when every node gives way does the reading fail, and the trouble panel and the command line say that no node read the range within the limit on questions and that the limit can be raised or a node added that reads the whole range. This machine keeps the width each node last answered, and the next reading starts from it. A node limiting its rate is waited for by the patience table; still limited, it is left alone for a few seconds (longer while it stays limited, at most half a minute), it gives way in that reading, and its share of what other nodes can give goes to them at once; a rate limit, a broken connection and a time-out never cut a range. When a node says it lacks a method, the other nodes answer that reading, and that method is asked of it again after a few seconds; its other methods are asked as before. A rate limit never counts as a node lacking a method, nor does a node answering a wide log range with the code `-32601` alone, words not saying the method is missing, or in words naming the range (for example that ranges over 10,000 blocks are not supported).
- For an anchor several nodes confirmed alike, this machine keeps its block time and verdict and does not ask about it one by one again. The registry's logs read before over the same nodes are kept too, up to 64 blocks below the head that read reached: the next sync, or the command line's next run on its credential road, asks the nodes only for the blocks after that, so whether the chain has new anchors is still asked every time, and a different node list reads the whole range again. If the block changed (a different block hash), or the log a node returns differs from what was kept, it is asked about again. A reading from one node is kept marked as one node's: only a later reading from one node (a verify, a network with one node) takes it whole, never one several nodes must agree on; where its block time, the sender's code and the transaction proved themselves, a reading of several nodes asks each node only its receipt. An unproven verdict is not kept. When a node of the list didn't answer (it declined, gave way, broke, timed out or was still rate limited after waiting), what the nodes that answered read alike is kept; with one left, it is kept marked single-source, and a later reading that takes it is single-source too. To ask about everything again, use "Check everything again" under "Advanced options" in Settings > Local data.
- The notice input a grant carrying the revocation member is read by (the revocation notices and the succession book's accessions) is kept the same way: what several nodes read byte for byte alike, up to 64 blocks below the head, with what each log was judged to be; the next read asks only for the blocks after it and judges only the logs there, and between a revocation's read before sending and its read back only the new blocks are read. Who is in office and whether a grant is withdrawn are judged from the records every time. Each node's receipts, the notices' transactions and the code around each notice are asked in batches (at most 20 questions each); a node that takes no batch is asked one question at a time. The check page keeps the notice input too (the chain's public record, saying nothing of whose grant is checked); it still keeps no issuer's anchor logs. The command line's reads run outside a home (none of `--data`, `--vault`, `--ledger` names a home; an AI app's tools that run them alike) keep this in `cli-read/` in this machine's folder: in the clear, readable and writable by you alone, holding only what the chain says to anyone, each node named by a digest of its address. "Check everything again" clears these too.
- When these records cannot be written (the disk full, the folder read-only) the reading still finishes; the desktop says `READS_UNKEPT` once in the trouble panel, and a command line answer carries `unkept`, the parts not written and why; the next read starts over.

**Keyboard shortcuts** (⌘ in the table is the Command key on macOS and the Ctrl key on Linux and other systems; ⌘L, for example, is Ctrl+L on Linux):

| Keys | Action |
|---|---|
| ⌘1 to ⌘6 | Open the first six sidebar pages in order |
| ⌘[ / ⌘] | Back / forward |
| ⌘, | Settings |
| ⌘L | Lock |

Shortcuts do nothing while the passcode gate, the wizard or a card is open.

On macOS the menu bar follows the app's language: the app's menu holds About (a small window with the icon, the name, the version and the date of this version), Settings… (⌘,, grey while the gate, the wizard or a card is open), Services, Hide, Hide Others, Show All and Quit; Edit holds Cut, Copy, Paste and Select All, which also work in the system's file panels (paste a long path into "Go to"); Window holds Minimize (⌘M), Zoom and Close (⌘W), which closes the window as its close button does.

#### 4.2 Lists and detail pages

List pages have a search field at the top. Lists whose rows carry an anchor time (Cases, Verdicts, Ledger, the guild's History, the verifier's Tasks, Exit pass and Citations) have two more fields beside it, "Start date" and "End date": each opens a month calendar; pick a day to fill it in, with "Today" and "Clear" at the foot. With dates set (either one may be left empty), the list keeps only the rows whose anchor block time falls between the two days (both included), and rows not yet on chain are left out; days are counted in the time zone of Settings > Language and time. On a narrow window the two date fields move to a row under the search field.

Click a row to open its detail page; use the toolbar's back arrow or ⌘[ (Ctrl+[ on Linux and other systems) to return. As you scroll down a detail page, its title moves up into the toolbar.

On a narrow window, pages with a side column move the side column below the form.

#### 4.3 Bars at the top of the page

In these cases a bar appears at the top of the page, one at a time:

| Bar | When |
|---|---|
| "Ledger chain broken; read-only" | The ledger check found a broken chain. "Go to Restore" opens Settings › Local data, where you can restore from a whole-machine backup or reconcile under "Advanced options" |
| "Ledger handed over to a new key; read-only" | This ledger has been handed over |
| "The ledger has not been checked against the chain", or "N records on chain are not on this machine" | An imported identity whose ledger is not fetched yet (see "Fetching the ledger" under Storage); "Look up" goes to Settings › Local data, where the red frame fetches it |
| "Handed over to another place; read-only until taken back" | This ledger was handed to another place with `hand-over` (see "Handing a ledger over"); nothing is written here until it comes back and `take-over` takes it in |
| "Read-only: …" or "Read-only: No lock" | Another GALEED window holds this data folder, so this window can only read |
| "Another machine is writing to this data; read-only here" | The data folder is on a synced or removable drive and another machine is writing it. "Write from this machine" on the bar moves writing to this machine, and the other machine becomes read-only; the app first checks the end of the ledger against the chain, and it can be written once that is done |
| "Writer mark unreadable by this version; read-only here" | This data's writer mark was written by a newer version or is damaged; nothing is changed. Once nothing else writes this data, "Write from this machine" takes it over; it too is checked against the chain before it can be written |
| "Old data · date · view only" | You are viewing data that was set aside; "Return" goes back to the current data |

#### 4.4 Buttons and confirmation cards

**Button colours show their role**

- **Blue**: the main action on the screen. At most one per screen.
- **White**: every other action.
- **White with red text**: opens a confirmation card or the next step. It does not write anything itself.
- **Solid red**: writes to the ledger or sends to the chain the moment it is pressed. It appears only on the card that does the writing.
- **Frameless** (such as "Later" and "Exit setup"): a minor way out; it writes nothing.

**How writing works.** Every action that writes to the ledger or the chain writes only when you press the solid red key on its card; "Cancel" or Esc writes nothing. The card says what will be written and at what cost, with machine values under "Details". The gas limit of each transaction is one and a half times the gas the nodes estimate (rounded up), with no other ceiling; putting on chain, sending ETH, key changes and moving an old key's balance all go by this one rule, and gas not used is not charged. On OP-stack chains such as OP Mainnet the fee cap includes the transaction's L1 data fee, the balance must cover both, and a resend's offer counts it too; when a whole balance is moved, twice this fee is set aside and what is not used stays with the key it came from; if the data fee cannot be read, nothing is sent. Before a transaction is sent again, as it was or with higher fees, GALEED checks that no earlier nonce of this account on this chain is still empty; if one is, nothing is sent and the empty one is named: send any transaction from this account on this chain first, then send this one again. A transaction counts as dropped once every node that answered says it does not hold it and at least two answered (one silent node does not stand in the way; with a single node set, its answer decides). A take-up request imported for a key handover is checked the same way, before anything is declared: have the new key export it again. Cards such as "New record" and "Add note to entry" are filled in and written on the same card; two-step cards such as "Key handover" take "Next" first, and the solid red key comes on the second step after you check it; putting on chain, deleting a record and the like first show a confirmation card to check.

**Cards in general**

- Only one card is open at a time, and clicking outside it does nothing.
- Machine values (entry IDs, transaction hashes, raw verdicts and so on) sit in the "Details" fold. Options you rarely need sit in "Advanced options".

**Long actions** show progress inside the button and a check mark when done. On failure the button turns red and shakes.

**When a field is not right**, its box turns red. If something was filled in, the reason is one line of small text at the right end of the line the field's name stands on (on a row with its name at the left, between the name and the box); a reason too long for the room ends in "…", and the whole sentence shows when the pointer rests on it or on the box. A field left empty that must be filled is only outlined red, with no text. What is found wrong only when you press "Add" or "Save" is shown the same way, with no toast; changing the text takes the red outline and the reason away. What concerns the whole card (the chain's time could not be read, overlapping grants, nodes not answering and so on) is said in a bar above or below the card. Neither takes room: the fields stay where they are with them or without.

#### 4.5 Toasts

Results appear as a small card at the top centre of the page. Only one shows at a time; a new one replaces the old.

- **Ordinary toasts** stay for about 3 seconds.
- **Error toasts** say what happened on the first line and what to do next on the second, and stay for 6 seconds. They have "Close", and "Show details" when there is raw text; once details are open the toast stays until you press "Close" or "Hide details" (after hiding them it stays another 6 seconds).
- **Alert toasts** start with "Alert:", have "Close", and stay for 6 seconds.
- If a task finishes after you have left its page, its toast has "Look up", which takes you back there.

**What raises a toast**

- An action you pressed raises one toast when it finishes, whether it succeeded or failed.
- Reads the app does by itself toast only on failure. Network failures raise no toast at all; when a sync could not read, the status line shows "Sync failed".
- Errors on a card are written on the card, with the raw message under "Error details", and are not toasted as well.

#### 4.6 Dropping and choosing files

**Drop zones.** You can drop a file in, or click the zone to open the system file dialog. Cancelling the dialog changes nothing.

- A drop zone takes one item at a time. Dropping several files shows "Drop one item at a time. Put multiple files in a folder first." and takes none.
**Dropping onto the window.** While the window is unlocked and not in the wizard, drag a file anywhere onto it (outside a page's own drop zone): a layer rises over the window reading "Release to open", with the kinds this seat takes on the line under it. Releasing sends the file by its kind where that kind is opened, the same way the page's own drop zone takes it:

| Kind | Goes to | Seat |
|---|---|---|
| Evidence pack folder | The Verdicts page, with this folder as the chosen pack | Judge |
| Dispatch note | The Tasks page: imported at once, and its task opened | Verifier |
| Subscription invitation | Subscriptions: received at once | Verifier |
| Report file | Report › Write a report, with this file as the report's body | Verifier |
| Pass PDF or image | "Check a pass", with this file as the pass read | All three |
| Whole-machine backup (`.galeed`) | "Restore from a whole-machine backup", with this file chosen | All three |

- The kind is read from the file's content, not its name: a folder holding an evidence manifest is a pack; a dispatch note or an invitation is recognised as such; a PDF or image carrying a pass's code is a pass. In the verifier seat any other file is taken as a report's body.
- A file this seat does not take shows "This file is not recognized", with "This seat takes: …" on the second line, and nothing is done.
- Dropping several files at once shows "Drop one item at a time. Put multiple files in a folder first." and takes none.

**Choosing a path.** Wherever a folder or file path is needed, a row shows the chosen path ("None selected" when none), with "Choose a file", "Choose folder" or "Choose a file or folder" (by what that place takes) beside it. On macOS "Choose a file or folder" opens one dialog that takes either; on Windows and Linux it first shows an "A file or a folder" card, and "Choose a file" or "Choose folder" there opens the dialog. Output locations are chosen the same way: backups default to the last place used (the first time, you choose); a key file has no default and must be chosen.

---

## 5 · Passcode, lock and recovery

#### 5.1 The passcode gate

On a machine with a passcode, GALEED opens with the passcode gate: "Enter passcode" and eight boxes.

- The eighth character submits the passcode, and the card shows "Verifying…".
- A wrong passcode shakes the row and shows "Wrong passcode. N tries left".
- After 5 wrong tries the card becomes "Locked", and only recovery remains.
- Under "Forgot passcode" is "Check a pass": it opens while locked and with no identity, since checking a pass at the door needs no passcode of this machine (see "Check a pass" in [this desk's own part](DESK-en.md)).

The count of wrong tries is kept on disk and survives restarting the app. This limit stops someone sitting at the machine from guessing. Against someone who copies the key store file away, the protection is the passcode itself and the encryption work every try has to repeat.

Three other cases:

- If the key store's encryption settings are below this machine's standard (for example, someone lowered them), the gate says "Encryption settings are below this machine's standard." and "Enter your passcode to re-encrypt at this machine's standard." That try is not counted as wrong; the correct passcode re-encrypts the store at this machine's standard.
- If the key store file turns out to be damaged when unlocking or setting a passcode, the app says "The key store file is damaged." and does not touch the file.
- If the key store file cannot be read at start, the passcode side shows "The key store cannot be read" with the reason and the file's path; the first-run wizard does not open and no new key store is made (the keys are still in that file). "Move this machine's data aside and start over" below it sets the whole machine folder aside and opens the first-run wizard, to restore from a whole-machine backup or the recovery words.

#### 5.2 Locking and auto-lock

"Lock" in the sidebar, or ⌘L (Ctrl+L on Linux and other systems), locks at once:

- The master key is wiped from memory, the data folder is closed and everything shown from it is cleared, including recovery words shown on screen.
- No new background work starts: ledger checks, chain reads, sending the pending queue and waiting for receipts. A send, receipt wait or write already under way finishes first, then the master key is wiped.
- While locked, actions that need a key are refused: "The key store is locked." and "Unlock with your passcode, then try again."

After you unlock, the data folder reopens and the app catches up once: any ledger check that is due runs, and the pending queue goes back to waiting for its receipts.

**Auto-lock** is in Settings › Identity key and is on out of the box. After the "Idle time" passes (1, 5, 15, 30 or 60 minutes; 15 by default) with no activity, the app locks itself. Any key press or mouse movement restarts the clock. With auto-lock off, the app locks only when you press "Lock" or quit. Transactions already sent are not affected by locking.

#### 5.3 Forgotten passcode

On the passcode gate, press "Forgot passcode" to reach "Recover". Only the **primary identity's** credentials can reset the passcode:

- **The primary is a recovery-phrase identity**: the card reads "Enter the primary identity's recovery words to reset the passcode." Fill in the 12 words.
  - You can paste the whole phrase into any box; it spreads out from that box onward.
  - Every box shows dots, and a word not on the word list is marked red.
  - Below the boxes, the fold "Recover with a key file" takes a key file exported from any seat of the primary identity ("Write the key file" in Settings > Identity key), with its "File password", instead of the words.
- **The primary is an imported local-key identity**: the card reads "Use the primary identity's key file to reset the passcode." Press "Choose a file" to pick the key file exported from the primary identity, and enter the "File password". A wrong password gives "Incorrect password."; a file that is not a key file, or whose encryption parameters are out of bounds, is refused before any decryption work starts ("The keystore file format is not recognised.", "The keystore file has invalid encryption parameters.").

Then set a new passcode, entering it twice ("Set a passcode", then "Enter it again"). On success the wrong-try count is cleared, the old passcode no longer works, and the toast reads "Recovered, passcode reset".

- A secondary identity's words or key file are refused: "This belongs to a secondary identity." and "Only the primary identity recovers the passcode; use the primary's, or restore from a backup."
- Without a primary identity (no identity on this machine yet) there is nothing to recover with; a machine locked out like this offers to reset the empty key store instead.
- "Cancel" returns to the passcode card. Once the gate is "Locked" there is no "Cancel": only recovery remains.

#### 5.4 Restoring from a backup at the gate

At the bottom of the recovery card is "Restore from a whole-machine backup":

1. Choose a whole-machine backup file, enter the "Backup password" and press "Recover".
2. "Replace this machine with the backup?" shows the backup's name and contents. Press "Replace".
3. "Set a new passcode", entering it twice.

The machine's identities, keys and data are replaced by the backup's, re-encrypted under the new passcode, and the wrong-try count is cleared. The toast reads "Restored from backup" followed by what the backup held. Common refusals:

| Message | When |
|---|---|
| "Wrong backup password." | The backup password is wrong (not counted as a wrong passcode try) |
| "Not a Galeed backup." | The file is not a backup |
| "The backup comes from a newer version." | Update the app first |
| "The backup contents are malformed." | The backup file is damaged |

#### 5.5 Resetting an empty key store

If a passcode was set but no identity was ever created, and then 5 wrong tries lock the gate, there is nothing in the store to recover. The card says so and offers only "Reset key store":

- It deletes the empty key store and returns to wizard step 1, with the toast "Key store reset; you can set it up again".
- Setting a new passcode then creates a new master key. Any local data sealed under the old key, which can no longer be opened, is moved unchanged into a `set-aside` folder in the machine folder (numbered if that name is taken). Nothing is deleted.
- While the store still holds any identity, this button does not appear.

---

## 6 to 10 · The seats and notifications

The judge's, the guild's and the verifier's pages, a full walkthrough of each, and the Notifications page are in sections 6 to 10 of [this desk's own part](DESK-en.md).

---

## 11 · Settings

"Settings" in the sidebar opens a list of sections, one row each with an icon before it; click one to open it. Every seat has the eight sections below; this desk's own sections ("Tokens", "ZIKARON") come after "Local data" for the seats that have them (see [this desk's own part](DESK-en.md)).

| Section | Contains |
|---|---|
| "Language and time" | Interface language and time zone |
| "Display" | Appearance: light, dark or follow the system |
| "Identity key" | Identities, passcode and key backup |
| "Network" | The home's network, and which nodes it connects to |
| "Notification settings" | How often the ledger is checked |
| "Local data" | Encryption, backup and data folder |
| "Command line and AI control" | Terminal and AI agent automation |
| "About" | Version and setup check |

**Where settings are kept**

- The appearance and the last language chosen are kept on this machine. They apply to every identity and are used on the passcode gate too. Auto-lock, the record of the last whole-machine backup, "Proxy", "Putting on chain from the command line" and the command line's two switches are kept on this machine as well, shared by every identity; they are encrypted and read only once unlocked (see Appendix B).
- Everything else is kept in the current data folder. Without a data folder, or when it is read-only, these cannot be changed: the page stays as it was and a toast gives the reason.

#### 11.1 Language and time

- **"Language"**: "中文" or "English". The choice is kept on this machine (the passcode gate and the first-run wizard use it; the first-run wizard switches it too) and, with a data folder open, in that folder's settings; a data folder that can only be read refuses the change.
- **"Time zone"**: "Follow the system" (the default) or "UTC". Every moment in the window is written in this zone, with no zone mark.
  - Every time in the window is shown in it. The full form is `2026-09-24 23:46:12`; narrow places show only the date or `MM-DD HH:MM`.
  - If the system time zone cannot be read: "The system time zone could not be read; times show in UTC".

#### 11.2 Display

The "Appearance" row: "Light" (the default), "Dark" or "Follow the system". It takes effect at once.

### Identity and keys

Settings › Identity key.

A card at the top shows the current identity's name and its seat and kind. "Copy address" copies the current seat's signing address. The card's three readings:

| Reading | Meaning |
|---|---|
| "Identity address" | The current seat's signing address; when its key cannot be found, the reason: "No signing key yet" or "Key not in this machine's key store"; for an empty seat of a local-key identity, "Unoccupied", and a note at the top of the page reads "This key is already used by the other identity. This identity cannot sign and has no data folder." |
| "Ledger root chain" | The name of the home's ledger root chain; with no network yet, "No network set yet" in amber. The signing key's gas balance on each chain is in Settings > Network, one group per chain |
| "Backup status" | "Recovery phrase confirmed, key file exported", "Recovery phrase confirmed", "Key file exported" or "Not backed up"; when the exported key file is not on disk right now, "Marked as backed up, but the file is not there now" |

**The "Passcode" group**

- **"Change the launch passcode"**: one field at a time: the current passcode, the new one, the new one again; a field filled moves on to the next by itself, and the last is changed with "Change the launch passcode". A new passcode the rules refuse is said at its field. The toast reads "Passcode updated". A wrong current passcode counts as a wrong try.
- **"Auto-lock"**, and while auto-lock is on, **"Idle time"** below it (see 5.2).
- With no passcode yet, the group has only the "Passcode" row, reading "No passcode yet", with "Set passcode" at its right.

**The "Export" group**

- **"Write the key file"**: a standard keystore file for use in other wallets. A key file exported from the primary identity (any seat) also recovers the passcode at the gate. Steps:
  1. Enter this machine's passcode.
  2. Enter a file password in "Password" (hint "At least 8 characters") and again in "Confirm password". The strength reading is only a guide and never blocks you.
  3. Choose the folder under "Saved to" and press "Write the key file".
  - The file can be read only by you. The app reads it back to check it; only then does it say "Key file written" and update the backup status.
  - The row is unavailable while the current seat has no signing key.
  - For an imported identity, the judge seat's evidence receiving secret is kept in this machine's key store: a key file does not carry it, only a whole-machine backup does; an identity with a recovery phrase computes it from the phrase.
- **"Show recovery phrase"**: after you enter the passcode, the 12 words are shown. "Hide and close" clears them. A local-key identity has no recovery phrase: this row is unavailable, noting "No recovery phrase for this identity. Back it up with a key file."

**The "Identity" group**

- **"Primary"**: "This identity" when the current identity is primary, else the primary's name, with "Change the primary identity" below. The primary identity is the one whose recovery phrase or exported key file recovers the passcode.
  - On the "Change the primary identity" card, enter this machine's passcode and press "Change the primary identity".
  - The old primary becomes a secondary identity. Every key and all local data are re-encrypted under a new master key; the passcode stays the same. The change happens completely or not at all.
  - A local-key identity imported from a raw private key must export its key file before it can become primary.
  - It is refused while a data folder is not where it should be (an external drive not connected) or while background writes are running. Try again later.
- **"Switch identity"**: its right side says how many there are ("N in all"); with only one identity it reads "Only one" and cannot be pressed. It lists every identity, the one in use marked "In use" and the primary one "Primary". Click a row to expand it and see every seat's full address; only "Switch" actually switches.
- **"New identity"**: an optional "Label", then generate, write down and check 12 words, as in wizard step 3. A new identity takes the network chosen in its "Network" row as its ledger root chain: "Ethereum mainnet", "Custom" (the add-network sheet opens; chosen once it passes the check) or "Test mode · Sepolia"; its homes keep that ledger root chain.
- **"Import key"**: three tabs, "Recovery phrase", "Private key" and "Key file".
  - Recovery phrase: 12 boxes; the whole phrase can be pasted.
  - Private key: 64 hexadecimal digits, with or without 0x.
  - Key file: drop in the keystore file and enter the "Key file password".
  - A "Network" row, as for "New identity", chooses the chain the identity's home is made on ("Custom" chosen once it passes the check).
  - For a private key or key file, choose "Import as which identity" ("Judge", "Guild" or "Verifier"). The key fills only that seat; the others stay empty.
  - On a machine with no identity yet, the imported one becomes primary. A private key then exports its key file as it is imported: the form adds "Password, at least 8 characters", "Confirm password" and "Saved to", and the identity is created only after the exported file is read back and checked. Left empty, it is refused with "This identity has not exported its key file.".
  - An optional "Label". Press "Import identity".
  - Imported where identities already exist, it is secondary and cannot recover this machine's passcode. An identity already on this machine is not imported twice, but if its keys are missing, importing it puts them back.
  - An imported identity cannot write until its ledger has been checked against this key's records on chain (see "Fetching the ledger" under "Storage").
- **"Rename"**: change an identity's label. It only helps you tell identities apart and affects no verdict.

New and imported identities are secondary. The exception is a machine with no identity yet, where the first one created becomes primary.

**Deleting an identity.** "Delete this identity" at the bottom:

- **The primary identity cannot be deleted directly.** First make another identity primary ("Change the primary identity"). If it is the only identity, create or import another one first.
- **Deleting a secondary identity**:
  - The card states the consequence ("The ledger can no longer be continued" in the judge seat, "Grants under this identity will no longer be yours" in the other seats) and lists which seats' ledgers already have entries.
  - Enter this machine's passcode and press "Delete this identity".
  - Only the keys in the key store and the identity's registration are removed. The data folders are kept. A key another identity on this machine still uses (a seat changed to it) stays.
- **An identity never backed up cannot be deleted** (the recovery phrase does not count for a seat whose current key does not come from it, which needs that key's own key file unless another identity here holds the key), unless a handover from its key is already recorded in one of its ledgers: "The key this identity uses now is not backed up, so it cannot be deleted." and "Export its key file first, or confirm the recovery phrase if the key comes from one, or record a handover."
- In the judge seat, change the signing key first ("Rotate signing key" in the identity group of Settings > "Identity key"); otherwise a new key cannot continue the ledger. In every seat the new key is another key of that seat: a key this machine holds for another seat is refused by name (`succeed-not-own`) and nothing is sent. On the command line (`judge-succeed`, `roster-succeed`, `papers-service-migrate`), `--estimate on` only prices it: for each chain how many transactions, about what fee, and what each of the two keys lacks; `roster-succeed` does not publish the roster, card and covenant again, and its estimate leaves them out.
- A key change sends several transactions on every chain of the home: one to declare and one to take over; in the judge seat also the succession entry, and the judge document if one was published. On the ledger root chain the old key's balance is also moved, and for a judge or a guild that has stopped, one more keeps the new key stopped; plus the receiving key for a judge, the roster, card and covenant to publish again for a guild, and the service list for a verifier. The sheet's "Transactions on each chain" gives the count and the rough fee chain by chain, says how much a key is short where it cannot pay (that much added is enough), and says the fee was not read for a chain it could not read.
- A key that has handed its record on is retired: it signs no ledger entry and no venue action, and it is deleted like any other key once it is no longer the binding evidence keys are picked by (`E_KEY_BOUND` until then).

**"Details"**

- The current seat's key address, and every seat's full address ("Unoccupied" for an empty seat).
- "Backup file": when the key file was exported, if it has been; another row says whether that file is on disk right now: "The file is there now", "Marked as backed up, but the file is not there now" or "No key file has been exported".
- "Created": the date this identity was created, or "Not recorded".
- "Saved to": "This machine's key store (passcode encrypted)".
- Derivation paths, for recovery-phrase identities only.
- The identity list file.
- "Signing domains", and "Content kinds this identity signs" in its current seat: each seat signs only the domains registered for it.

#### 11.4 Network

The network is the home's: the chain it was made on is its ledger root chain (see Appendix A) and never changes; this page can also add more networks. Each chain's id, registry contract and start block go with that chain; the page shows them and cannot change them. What you can change is which nodes each chain connects to.

**Overview**: the first line says how many chains the home has and how many are online ("1 chain · online", "1 chain · not online", "N chains · all online", "N chains · M online"; "Not read" before any read, "No network set yet" with none), and on the right one key, "Read chain". When the last read failed it says "This read failed: …" with the reason; when some nodes give no answer, a fold "What each said" appears with how many did not and what each said.

**One group per chain**: the group's head is the chain's name, with a small tag ("Ledger root chain" on the root chain, "Test mode" in a test-mode home) and that chain's last reading ("N nodes agree", "Only 1 node responded; no cross-check", "Unreachable" and so on; "Not read" when the ledger was last not read on this chain, with a row in the group giving the reason). Each node is a row, and the key at a row's end removes it; in the "Add node" cell below, write `https://…` and press "Add" or Return, and it is kept on that group's chain. An address with spaces in it ("A node address has no spaces"), one already listed ("This node is already listed") or one that does not read is not added, and the reason is under the cell. Below come the chain's registry contract and other addresses, and under them a "Gas balance" row: the current seat's signing key's balance on this chain (in ETH on a preset chain, a bare number on a chain you added; amber when 0), "Not read" before any read, or "This read failed: …" with the reason. On the ledger root chain this row and the sync toast show the same reading; other chains are read on entering this page and on "Read chain". Under the chain groups is one "Add network" row (see below).

**"Reading and anchoring"**: "Most requests per node", "REST API mode", "Auto put on chain" and "Proxy".

**"Most requests per node"**: a row whose cell takes a whole number from 1 to 1000 (256 by default); "Set limit" keeps it in this home's settings, stored with the node list, and the command line and AI apps read the same number. A number outside that is not kept, and the line over the cell says "A whole number from 1 to 1000". At 1 no range is cut.

**"REST API mode"** is a switch, off by default, kept separately for each data folder. While it is on, each chain group has a "REST API" part listing that chain's REST rows: each REST API is a node just as an RPC node is, in the same agreement, single-source reading and chain scan; switched off, its rows stay and none is asked.
- Etherscan (its V2 API), Blockscout, and services that answer as Etherscan does are supported, known by the Base URL's host.
- One row each: the service, the Base URL, and "Key ••••" with the key's last four characters; when this machine keeps no key for it, the row says "No key on this machine"; an Etherscan row without a key is not asked and is named once in the reading, any other service is asked all the same. The key at a row's end removes it together with this machine's key for it.
- At the card's foot, fill in "Base URL" (`https://` only, no query) and "API Key", and press "Add"; only Etherscan must be given an API key, Blockscout and the others can go without. One service (one host) counts once: one already listed whose key this machine keeps is refused, "This service is already listed; one service counts once"; one whose key this machine lacks takes the key alone, its row as it was.
- The key is kept in this machine's encrypted machine settings, never in the ledger, and the whole-machine backup carries it; a saved key is never shown again. Another machine opening the same data folder shows "No key on this machine" in the REST rows; add the row's Base URL once more there.
- Or give no key here: start the window with the environment variable `GALEED_REST_KEYS` naming a keys file (one `<service> <key>` per line, the service a host or `etherscan`, `blockscout`, `etherscan-like`; blank and `#` lines skipped), and a service this machine holds no key for takes the file's; leave "API Key" empty when adding, and the row says "Key from the keys file given at start". A key this machine holds comes first; the file's keys are written into no setting, backup or reading, and never shown. A window opened from the Finder or the Start menu carries no environment variable, so start it with the variable (on macOS, `open --env GALEED_REST_KEYS=<file> <app>`). A file that does not read, is not UTF-8 or has a line that is not "service key" is named at the foot of the card for which of these it is, and none of it is used; the rest goes on.
- A question a service cannot answer (such as Etherscan's balance at a given block) gets no witness from it: the reading says single source as it is, with "This service does not serve this request".
- A REST row is asked every question the RPC nodes are, at once; its head is the block its service has indexed, and the head a read takes is the lower of the first two nodes' heads. A question asked at that block that one node answers while another says it does not have the block yet is asked again: while that node's own head is short of the block, by the settling table, 13 seconds at most in all; when its head is past the block, by the wait table for falling behind, 15.75 seconds at most in all; still answered by one node, it is single-source, and a read such as saving the registry is refused with words that say it may be tried again later. Every read asked of several nodes is asked of all of them at once and stands once two give the same answer; the others are not waited for and what they bring later is not used. Etherscan is asked at most three questions a second.

**Log index nodes.** Below each chain's nodes is a part of its own, "Log index nodes", saying "Used only to read logs". A node here is asked for logs, its own head and its chain ID alone; receipts, transactions, blocks, balances and contracts are asked of the nodes above as before. One row per node, the key at a row's end removes it; in "Add log index node" below, write `https://…` and press "Add" or Return; an address that does not read is not added, the cell turns red with the reason on its name line. When a chain has a log index node, a read of logs first asks it once for the whole range and uses what it reads; the logs it gives are used as given, not checked one by one against the nodes above: when a record went on chain is its word alone, and a log it leaves out goes unnoticed, while what an entry says is still proved by its hash and signatures, and amounts and seats are still read from the contracts; a read that names no contract (finding a standard venue's cases) is asked of the nodes above only when the chain has no log index node; with one, it is put to the log index node alone: when that gives no result the read is not complete, saying so, and when its head is behind, even short of the read's first block, the read waits for it to catch up (13 to 60 seconds), and if it is still behind when the wait runs out the read is not complete, saying the index is behind, and the nodes above are not asked instead; when it does not connect, refuses, answers for another chain or answers out of shape, the nodes above are asked as "How the chain is read" says, and the reading and the command line's `unread` name it as not used (`LOG_INDEX`); when its head is behind, the nodes above answer the blocks past it. Logs read from it alone: a read that then checks receipts and transactions with every node (self-audit, the exit gate, door checks) judges single source by the facts the nodes answer; a read of logs alone (company events, venue reads) is marked "From a log index node", and the command line's `sourcing` says `log-index`; one answered by a single node is still marked single-source. A log index node the preset gave is used while the chain has at least one public node; when every node is on this machine or a private network (a local fork, say) it is not asked, and its row says "Not in use · this chain's nodes are all on this machine or a private network", or, with no node at all, "Not in use · no nodes set up for this chain"; a public node added makes it used again. One added by hand is always used.

The "Auto put on chain" switch is off by default and kept separately for each data folder; see "Ledger" in [this desk's own part](DESK-en.md). The nodes, registry contract, chain ID and start block in full are under "Details" at the foot of the page.

- Saving other nodes or REST rows voids the gas estimate and fees in hand; the "Put on chain" card estimates again the next time it opens.
- To read the chain by hand, use the sync key on the status line at the foot of the sidebar (see "Sync" in 4.1).

**Node connections.** A node address starts with `https://` or `http://`. For https nodes, the certificate and host name are checked on every connection; if the certificate fails, the chain cannot be read. When a node refuses or a connection fails, the message names the cause (rate limit, credentials needed, wrong network, certificate, timeout and so on), with the node's own words under details. When a node's address resolves to several IP addresses, each is tried; every question has one overall deadline that covers connecting, sending and reading; a rate-limited node is asked again after waits from one table; a node that does not say which chain it is on is not asked again in that action, and the next action asks it anew. An access key inside a node address (in its path or query) never appears in any message, detail or log.

**"Proxy"**: how connections to nodes go out, one setting for every identity on this machine; checking for and downloading updates reaches the release page this way too. Nodes on this machine (`localhost`, `127.0.0.1` and the like) are never reached through a proxy.

- **"System"** (the default): follows the system's proxy settings: first the automatic configuration script (PAC) at the address the system names, then the proxies and exceptions typed into the system. The system's "automatically detect proxy settings" (automatic discovery) is not read: the app never looks for `wpad` by name, and a system with only that switched on counts as one with nothing set (straight); to use a proxy such a network gives, enter its configuration script's address or the proxy in the system. The app fetches the script itself (never through a proxy; at most 1 MiB within 5 seconds): an `https://` address from anywhere (its certificate checked); an `http://` address only on this machine, a literal loopback address (`127.0.0.0/8`, `::1`) or the name `localhost`, judged as written with no lookup. An `http://` script on another machine is not fetched, nor one a redirect points to on the way; the way goes without it (`PAC_REMOTE_HTTP`), and the remedy is an `https://` address or the proxy entered under "Custom proxy", whose address is on the line `PROXY host:port` of the script opened in a browser, or the network's administrator can give it (so nobody on the network can hand in a script; a remote `http` configuration script used before upgrading is no longer used after). A `file:` script is not read. The app runs the script in an isolated JavaScript engine (QuickJS): only the standard PAC functions, no network, files, modules or timers, at most 2 seconds, 8 MiB of memory and 512 KiB of stack a run; name lookups the script asks for are answered outside it, at most 1 second each. The script sees a node's scheme, host and port, never its path (where an access key often is). The ways the script names are tried in turn until one connects; `SOCKS` tries SOCKS5, then SOCKS4. A script that cannot be used leaves the way without one; when that way does not connect either, the failure's next step says the script's trouble and the way out (nothing is said when it connects, and there is no status line for it): a remote http script, "Proxy script is on remote http; not used. Set a custom proxy."; not fetched, "Can't fetch the proxy script. Start your proxy app, or set a custom proxy."; any other, "Proxy script failed (code). Set a custom proxy.". The command line says the same on its error line, with `--proxy` as the way out. The codes: `PAC_UNFETCHED` (not fetched), `PAC_SCHEME` (not an http/https address), `PAC_REMOTE_HTTP` (an http address on another machine), `PAC_TOO_LARGE`, `PAC_FAILED` (an error, or it does not parse), `PAC_TIMEOUT` (ran too long), `PAC_MEMORY` (memory or stack ran out), `PAC_NO_FUNCTION` (neither `FindProxyForURL` nor `FindProxyForURLEx`), `PAC_ANSWER` (its answer does not read). Where each system is read: macOS, the network configuration; Windows, the current settings as the system answers them (the machine's when it sets one for every user); Linux, the desktop's stored settings first (KDE's `kioslaverc`; GNOME, Cinnamon and MATE's GSettings), then `https_proxy`, `http_proxy`, `all_proxy`, `no_proxy`.
- **"Off"**: always connects directly.
- **"Custom proxy"**: fill in its cells: the type (HTTP; HTTPS, with TLS to the proxy too, its certificate checked; SOCKS5; SOCKS4), host and port, and for a proxy that asks who you are, the user name and password (as they are: no `%40` or `%3A` for `@` or `:`; SOCKS4 has a "User ID" cell only); press "Save". The port takes a whole number from 1 to 65535; a cell that is wrong is framed red with its reason on its name line (a password with no user name: the user name cell only framed red), and "Save" cannot be pressed. A whole address copied from proxy software (`socks5://user:password@host:port`, or `host:port`) pasted into the host cell is split into the cells; an address typed into the host cell is split once the cell is left, never mid-way; a user name or password the address does not carry stays in its cell. The password is kept in the encrypted machine settings; once saved its cell stays empty and its name line says "Password set". Saving with that cell empty and the same type, host, port and user name keeps it; change any of them and the password does not go along (it is never given to a proxy it was not given to), so type it again. Private (`10.x`, `172.16`–`172.31`, `192.168.x`), link-local (`169.254.x`, `fe80::`), this machine's and `.local` nodes never go through a custom proxy.
- **A proxy that asks for credentials**: when a proxy asks for a user name and password and none were given, the message says so ("The proxy asks for a user name and password", `PROXY_CREDENTIALS_MISSING`); when it refuses the ones given, it says that (`PROXY_CREDENTIALS_REFUSED`); either way the next step points at the custom proxy's user name and password cells. Following the system with a system proxy that wants a password is the same: enter that proxy with its user name and password as a custom proxy. The command line answers `E_UNREACHABLE` with the same `token`, and says how `--proxy` carries credentials.

With a VPN: a VPN that tunnels all traffic needs nothing here; one that only sets a system proxy (an automatic configuration script included) works with "System"; if nodes still cannot be reached, enter the proxy address the VPN gives under "Custom proxy".

**Add network.** The "Add network" row under the chain groups opens the add-network sheet: a segment "OP Mainnet" | "Base" | "Custom" (a home in test mode has "Custom" alone, and the chain ID of a network the app comes with is refused); the cells of OP Mainnet and of Base are preset and fixed; Custom takes a name, chain id, start block and RPC nodes (one per line); the start block can be left empty, and the app then finds the first block with contract code at the registry address, each read agreed by two nodes; when it cannot, the top of the sheet says why, and the start block must be filled in before "Next". The two required contracts (registry, succession book) are prefilled at their shared address. "Next" checks both on that chain; one missing or not the pinned code is crossed out and named at the top, and "Next" stays off; the cell at fault, or the line at the top, is brought into sight. Once it passes, the sheet closes and a sheet such as "Add OP Mainnet" opens:

- Five checks first: the required contracts, the nodes (the chain needs two nodes that answer and agree; the row says how many answer), the anchor queue (no batch out waiting for its receipt), the ledger root chain (judge: self-audit and ledger sync pass the exit gate), gas on this chain (the row says the current key's balance there); a row that fails stops here with its reason. Below them are this chain's nodes, to add or remove; a change checks again.
- The new chain's matches (judge seat, only when something is missing): the covenant's venues and the tokens its quotes are priced in that have no match found on the new chain are listed one by one, in two sections "Venues on …" and "Matching tokens on …". Standard venues are known by their code; one the built-in table has deployed on the new chain is not asked. For a standard of the built-in table the app first looks whether the standard's logic contract, whose address is the same on every chain, is deployed on the new chain, then finds the block it was deployed at and fills it in, to change if need be; when it is not deployed or cannot be found, the reason shows under the field and it takes the "Block this code was deployed at on …". For a custom standard known only by its code hash the app has no address to look at: leave the field empty and add the venue on that chain in the covenant editor once the network is added. An address venue whose code reads the same at the same address on the new chain is not asked; otherwise it takes its contract address on the new chain, read by "Check address", and a different code says "The code at this address differs from the original chain's". For a token a quote is priced in, the one token on the new chain in this machine's token table with the same name and decimals is not asked; otherwise it takes its address on the new chain, checked to hold a contract with the same decimals. Anything left empty stays behind. What is filled in is kept with the sheet: opened again after an interruption it is filled back, to change or clear.
- Confirm card: a table by chain, three columns "On <chain>", "Sends", "Est. fee", a total at the end; a fee not read says so. Venues the new chain lacks are listed under "venue(s) not carried over", to add afterwards with "Add to …" on the venue in the covenant page; quotes go over with their venues, each token swapped for the one found or filled in on the step before, and a quote whose token has no match there is listed under "quote(s) not carried over", to be priced again in that chain's tokens on the covenant page once the chain is added. A token filled in that does not check out is named on the card and "Add and send" stays off. "Return" goes back one step, "Add and send" sends.
- Steps: each step is ticked as it lands; the one running says "In progress", one not sent says "Not sent:" and why, and one sent but not read back yet says "Sent, not read back yet:" and why. For a judge, successions and migrations (anchored one by one in ledger order), covenant versions (one more version with the new chain's venues, anchored on every chain; the stored covenant draft gets the new chain's venues too), writing the chain into the home, the judge file (the same bytes on every chain, its basis listing every chain; a member only on a guild track with no judge file yet gets one here), open or closed, live broker declarations and client notes (one per chain, carrying that chain's id, anchored there); for a guild, card, roster, covenant (its next version, with the new chain's venues and quotes, sent on every chain), guild status, live broker declarations and the current dues declaration, the router not carried; for a verifier, the service list. Each step lands before the next; cut off, steps done are not sent again and opening the sheet again (the "Add …" row on the network page) and pressing "Continue" goes on from the step not done; the chain's nodes can be changed below first. A chain half added is not drawn among the network page's chains, nor counted in its head. A home whose key was changed adds a chain without touching the old key; earlier keys with a key-change record or a balance on the new chain are listed one by one before you confirm, along with whatever could not be read; the new chain's book starts from the current key. Once every step is done, the tokens filled in on the step of matches go into this machine's token table.
- An added network cannot be removed. From then on open/closed, guild status, referral and dues declarations, card, roster, covenant, judge file and service list are sent on every chain; a broker declaration that replaces another (`--replaces`) goes only on the chain of the one it replaces, and the alignment check does not count it.

**After adding chains.** Every chain is read at once: cases and notifications merge all chains, unsorted by chain; a chain that did not read this time is named at the top of the cases page and the others go on. Each action opens on the case's own chain. A small tag after the case detail's title names the case's chain (not shown with one network), and the wallet page has one row per chain under "Gas balance". On the covenant page, the "Add venue" card has a row per chain for each preset venue, each with its own "Add"; a preset the covenant already holds also has a row for a chain the built-in table has not deployed it on, and "Add" there opens the sheet of matches. Of ERAVON the presets list the new contract alone, "ERAVON - Escrow"; the earlier one, "ERAVON - Escrow (earlier contract)", is there only for a judge or guild whose published covenant declares it. Each is a venue of its own; one covenant can declare both, each with its own quotes (for moving over, see "Covenant" in the desk manual). "Add a custom venue" has a "chain" cell, and the venue goes on the chosen chain only; an address venue's code is read on that chain first, and with no such contract there it says "The chosen chain has no such contract at this address" and keeps what was typed. A venue's page has a "Chains" section: one row per chain, "Declared here" where it is, "The covenant on this chain does not have this venue yet" where it is not, with "Add to …" opening the "Add … to …" sheet of matches; after "Add to draft", publish a new version under "Publish". Quotes of a venue declared on several chains are written for every one of them. A guild engages on every chain by default, the confirm card naming a chain without the venue; draws go only on the case's chain. Another judge's ledger is read one window per chain his judge file declares, or over every chain of this home when he has none; a chain that does not read is named on the page, and the ledger is then not read in full rather than without lineage. On added chains a broker declaration and its client notes are declared again with that chain's id and anchored there.

**Cross-chain alignment check.** With two or more chains the page has one more card comparing this seat's set chain by chain (judge: successions and migrations, covenant versions, judge file, open or closed, live broker declarations and client notes; guild: card, roster, covenant, guild status, live broker declarations and client notes and the current dues declaration, and whether each roster member resolves to their current key on every chain; verifier: the service list). Aligned, one row; otherwise one row per "network · item", a chain not read with its reason; "Send n missing" sends them, "Check again" reads every chain again. When something went out but missed a network, the home page says "Not on <network> yet: <what>" and that guild or that engagement on the Guild page says "Not on <network> yet", until it is made up; an engagement is made up by opening it on the Guild page and pressing "Engage again". A member listed under an earlier address is named, for the guild to list again under the current one. A member only on a guild track with no judge file has the judge file row listed as missing, and "Send n missing" makes it and registers it on every chain. When a judge's venue has no quote on some chain, one more row "network · venue" says "No quote on this chain, so no case can come here"; it opens the covenant's "Fees" tab to add one, and is not among what "Send n missing" sends. A judge also has the switch "Also anchor rulings on the ledger root chain", on by default: a ruling made on an added network is anchored on the network of its case and once more on the ledger root chain, for a second fee. When off, it is anchored only on the network of its case, and readers of the ledger root chain alone, including a guild that has not added that network, see gaps in the ledger. Rulings made while it was off are not sent when it is turned on again; they are listed in this card and go when you press "Send missing". On the command line: `chain-align --home-rulings on` or `off`.

**Bridging ETH.** The Ethereum mainnet group has one more key beside its "Gas balance" row, "Bridge to OP": it deposits ETH of the current seat's signing key on mainnet to the same address on OP Mainnet over the OP official bridge. A grey key names its reason beside it (no deposit route leaves this chain, the target chain is not added (OP Mainnet not added yet; a test-mode home has the key on its Sepolia group too, always grey for this reason, as it cannot add networks), the official bridge contract has no code on this chain, the last deposit has not arrived yet, the deposit state could not be read). It opens the "Bridge ETH to OP" sheet: from, to, route, expected arrival, transactions needed and the fee, then a "Amount to move" box for an ETH figure, or "All" inside it for the balance less the fee; a balance that does not cover the amount plus the fee, or an amount of 0, is named under the box and "Deposit ETH" stays off. "Deposit ETH" first writes the deposit into a sealed file in this seat's home, and sends nothing if it cannot; then it signs and sends. The group then shows a line "Deposit {amount} to OP Mainnet" with its state (signing and sending, sent · waiting for confirmation, deposited · usually arrives within 3 minutes, past the expected time and not yet arrived, or the arrival on OP did not complete or failed), and "Copy transaction hash" at its end. While the network page is open and a deposit is in flight, each deposit is judged again every 30 seconds, and "Read chain" judges them again too; arrived, reverted on mainnet and abandoned ones leave the record, and on arrival the OP Mainnet gas balance is read again. A deposit resent at a higher fee under a new hash is followed to the one that landed. A lost record (on another machine, say) is found again with `chain-bridge-list --scan on`, which scans recent mainnet blocks, or `--tx <hash> --chain 1`.

**Withdrawing back from OP.** The OP Mainnet group has a key "Move to mainnet": it withdraws ETH of the current seat's signing key on OP back to the same address on mainnet over the official bridge; with no Ethereum mainnet in the home it is not shown. The "Move ETH to mainnet" sheet names the route, the days until it can be claimed and the two more transactions needed on mainnet (prove, then claim). "Withdraw" first checks that mainnet holds the fees for both, that the address holds no contract code on mainnet and that the mainnet portal holds a game it can be proven against; failing one, it is refused by name and nothing is sent; otherwise it writes the record and then sends on OP. The line then gives its key by state: waiting until it can be proven ("Prove" grey), can be proven ("Prove"), the proof was voided ("Prove again"), challenge period ("Collect" grey, with the time it can be claimed), can be claimed ("Collect"); with too little gas on mainnet the key is grey and says why. Proving and claiming each send one transaction on mainnet. A withdrawal judged failed stays in the list with no key and does not block the next. A record left without its hash (quit while signing, say) is looked for since its birth: the matching transaction on the chain fills it in, none drops it, and while this key still has a transaction pending on that chain it waits.

#### 11.5 Notifications

The "Ledger check" row says the interval now: "Every N seconds" or "Manual only". "Change interval" at the row's end opens the "Ledger check" dialog: one cell, "Interval (seconds)", taking whole seconds only ("Period must be a whole number of seconds" under it otherwise); empty or 0 turns the automatic run off. "Save interval" can be pressed once the value differs from the one saved, and says "Check interval set to N seconds"; "Cancel" saves nothing.

How alerts reach you is covered in section 10 of [this desk's own part](DESK-en.md).

### Storage

Settings › Local data.

**Overview at the top.** The first line says how the data is kept and whether it can be written: "Passcode-encrypted · Writable"; "Passcode-encrypted · Paused: the ledger needs checking against the chain"; or, whenever this machine may not write just now (another window is writing, the ledger was handed over or handed to another place, the chain broke), "Passcode-encrypted · Read-only here", by the same judgement as the read-only strip at the top; with "Reconcile now" on the right, which checks the local ledger against the chain when a network is set, or here alone when none is, and, if it passes, allows writing again. Three figures follow:

- "Ledger entries"
- "Last reconciled": when it was, the check result and "N entries"; "Not run yet" before the first reconciliation
- "Last backup": the time, or "Never". When ledger entries were added since, "N entries" follows the time and the figure turns amber.

"Usage" ("… of … used", with a red line under it when over the limit) is under "Data folder". What this machine holds ("N identities · N ledger entries · settings") is under "Contents" in "Details" at the foot of the page.

#### Backup and restore

**Whole-machine backup**: one backup file restores everything: every identity and key on this machine, all local data and all settings. It does not contain the master key, the passcode or the wrong-try count, nor the record of checked facts (asked again after restoring), or the data folders that deleted identities left behind.

The "Backup and restore" group has three rows, "Export a whole-machine backup", "View backup" and "Restore from a whole-machine backup"; the judge and verifier seats have three more: "Export archive" ("This seat's ledger records only, no keys"), "Restore from archive" and "Import an old ledger" (see "Archives" below). Where the backup stands shows in "Last backup" at the top, and in the "Whole-machine backup" row of the setup check on the About page. Never backed up, entries added since, or the last export not written or not read back: that row has "Export a whole-machine backup" on its right. Up to date: it reads "Done". One successful export clears it.

- "Export a whole-machine backup": the dialog's "Contents" row says what this backup holds; "Saved to" starts at the folder chosen last, else where the last backup went, else the Documents folder, and "Choose folder" at the foot changes it.
  1. Choose a password in "Backup password" (at least 8 characters) and repeat it in "Enter the backup password again".
  2. Enter "This machine's passcode" and press "Export".
  - The file is named `galeed-backup-YYYY-MM-DD.galeed`. A second export on the same day gets a number; nothing is overwritten.
  - While it exports, the dialog stays open and shows "Collecting", "Encryption", "Writing" and "Reading back" in turn, taking no back key or Esc. The app reads the file back and opens it to check it; only then does it say "Whole-machine backup exported" and close the dialog.
  - If you forget the backup password, the backup cannot be restored.
- "View backup": choose the backup file, enter the "Backup password" and press "Open". The card shows when the backup was "Created" and what it holds (how many identities, how many ledger entries). It only reads: not a byte on this machine changes; "Close" puts it away.
- "Restore from a whole-machine backup":
  - Choose the backup file with "Choose a file" at the foot, enter the "Backup password" and "This machine's passcode", and press "Recover".
  - The machine's identities, keys and data are replaced by the backup's. The passcode stays the same. Anything on this machine that is not in the backup is lost.
  - The restore happens completely or not at all.
  - Restored data is read-only at first. Press "Write from this machine" on the bar at the top: the app then checks the end of the ledger against the chain, and it can be written once that is done; without a network connection it is checked when there is one. When the chain holds records this machine lacks, their number is shown; use "Fetch ledger" first.
  - Old files that still cannot be opened afterwards are moved unchanged into the `set-aside` folder in the machine folder. Nothing is deleted. The message that the restore succeeded says where, and the Notifications page keeps an "Old data" row for this session.

With only a recovery phrase and no whole-machine backup, only data readable on chain can come back.

**Archives** (judge, verifier): only this seat's ledger records are packed, no keys. Each of the three rows opens its dialog: one row "Location" (a folder the three share; "Choose folder" at the foot changes it), with "Cancel" at the bottom left and the row's own action key at the bottom right.

- "Export archive": writes this seat's ledger records into an archive in a new folder `archive-<address>-<moment>` inside that folder (each export to the same place its own, none written over) and says "Archive exported". The case files others sent leave in it marked as coming from outside. Before exporting it reads the chain again, and only goes on when the ledger holds every anchor on chain (see "Leaving this machine" in section 12).
- "Restore from archive": the dialog lists the archives found at that location, one row each with the seat, the address and "N records"; clicking a row chooses it ("Chosen" at its end), and "Restore from archive" can be pressed once one is chosen. A restore runs four steps: "1 · Check format version", "2 · Verify each record", "3 · Reconcile with chain", "4 · Re-run self-audit"; afterwards a section "Restore from archive" follows "Backup and restore", one row per step with its lamp, the last row "Restored; matches the chain", or naming the step that did not go through. A step that did not run (no nodes, an earlier step stopped) says so as it is.
- "Import an old ledger": reads an old ledger in another layout from that folder, checks every entry again, and takes only those that pass into this seat's ledger; it says "Old ledger imported", with the count of entries that did not verify and were not taken, if any.

Restoring and importing write this machine's ledger: while this window cannot write (another window or another machine writes it), those two keys are grey.

#### Fetching the ledger (imported identities)

When you import an identity from its recovery phrase, private key or key file, its ledger does not come with it, and the key may have written elsewhere. So an imported identity can read but cannot write at first, and a card appears at the top of this page, "The ledger has not been checked against the chain". A ledger restored from a whole-machine backup, and one another machine wrote that you now "Write from this machine", are held the same way.

Whether it can write turns on one thing: this seat's ledger has been checked against this key's records on chain, and every record on chain is in the ledger. Where the ledger came from does not matter:

- After the import the app checks by itself, on the home's network and nodes. If the chain holds no record of this key (a new key, say) or every record is in the ledger, writing opens.
- After "Adopt in place" takes over an existing ledger folder, it is checked again, and writing opens if it matches.
- If the chain holds records the ledger lacks, the box changes to "N records on chain are not on this machine" and stays read-only. Two possibilities: newer entries exist elsewhere (fetch the ledger from a whole-machine backup or another machine); or this key signed another entry at the same position and put it on chain (a leaked key, or two machines writing at once), which no fetch can mend.

To fetch it from a whole-machine backup:

1. Choose a whole-machine backup, enter the "Backup password" and press "Fetch ledger".
2. The app takes this identity's ledger from the backup and compares it with this key's anchors on chain:
   - **Everything matches**: "Fetched N entries; all N records on chain are in the ledger: writing is open". Writing is allowed again.
   - **The chain has anchors the ledger lacks**: the box changes to "Fetched N entries; M records on chain are not on this machine" and stays read-only. Find the newer backup and fetch again.
   - Fetching looks at the entries alone: when every entry on this machine is in the fetched ledger, this identity's data here is swapped whole for the fetched copy (this machine's node table stays), and the previous data is kept as "Old data".
   - **This machine has entries the fetched ledger lacks**: a conflict card appears. After "Retrieve and replace" the data is swapped the same way, the machine's previous data kept as "Old data" and opened read-only with "Look up" in the "Old data" group on this page.

#### Data folder

Each seat of each identity has its own data folder.

- "Change data folder": choose another folder and press "Open data folder". Changing the data folder is changing the home: this identity's data folder for this seat is recorded as the new folder from then on, and the next launch opens it. A folder that does not open changes nothing, and the old data folder stays recorded.
  - Only a folder that is already a data folder (an older one missing a room counts) or an empty folder can be chosen (one holding only files the system leaves, such as `.DS_Store`, `Thumbs.db` or `desktop.ini`, counts as empty); an empty folder gets a data folder laid out in it.
  - Any other folder (a ledger folder made by the command line, a folder of documents) is refused: "This folder is neither a data folder nor empty.". Nothing is written there and the current data folder stays open. To take over a ledger made by the command line, use "Adopt in place" under "Advanced options" below.
  - A data folder that belongs to another identity or seat, or was sealed on another machine, is also refused before anything is written there.
- "Measure usage": counts the space used and the number of entries.
- An empty seat of a local-key identity has no data folder, so these buttons are unavailable.

**"Advanced options"**

- "Usage limit", a field in "bytes", then "Save limit"; Enter in the field saves as the key does, and "Saved" stands beside it once saved.
- "Move to an empty folder":
  - Choose a folder and press "Move". The data folder moves there and becomes this identity's data folder. The copy runs in the background and the key says "Moving"; meanwhile this data can only be read (writing and another move are refused), and only once copied and checked does the app switch to the new place, the old place unchanged.
  - If the chosen folder is not empty, the data goes into a new `GALEED` subfolder inside it.
  - The new place cannot be the current data folder itself or lie inside it (judged by the real path, symbolic links resolved): such a choice is refused with "The new location is inside the current data folder; nothing was copied."
  - The old location is left untouched; delete it yourself afterwards.
- "Adopt existing ledger folder", then "Adopt in place": takes over an existing ledger folder, re-checking every entry before connecting it. For an imported identity, the ledger is then checked against this key's records on chain, and writing opens if it matches (see "Fetching the ledger").
- "Writing": "Writable", or "Paused: the ledger needs checking against the chain".
- "Last reconciled" and "Reconcile now": checks the local ledger against the chain when a network is set, or here alone when none is, and, if it passes, allows writing again.
- "Check everything again": clears this machine's record of checked facts (see "How the chain is read" in 4.1); the next sync asks about every anchor again.

"Details" gives the data folder's path, the local data encryption, the path of the last whole-machine backup and the backup encryption, where the folder setting is kept, the instance lock, and any missing subfolders.

Only one window can write to a data folder. A window opened later can only read, and shows the read-only bar at the top; once the first is closed, come back to the later one or click in it, and it reads the data anew and can write.

#### 11.7 Command line and AI control

Settings > Command line and AI control: the `galeed` command in the terminal (an AI agent working the desktop from a terminal goes through it too), how the command line may work with the data this machine keeps sealed, and what happens when it puts records on chain. The two "Automation level" switches and "Putting on chain from the command line" are kept on this machine (in the encrypted machine settings), shared by every identity and every data folder; "Enable the galeed command" changes this user's command path on this machine.

**"Terminal"**

- **"Enable the galeed command"**: when on ("In the terminal"), typing `galeed` in any terminal runs the command line installed with the app: on macOS a link in `/usr/local/bin` (the folder is created if missing; the system asks for an administrator password in its own dialog), on Linux a link in `~/.local/bin`, on Windows the command line's folder added to this user's `PATH` (terminals opened afterwards see it). Turning it off removes only what the switch made. When the install already put the command line's folder on the command path (the `.deb` package on Linux; on Windows, the system-wide `Path`), it shows "Provided by the installed package"; installed by the Windows installer, the install record it left decides: with the install folder added to that side's `PATH` it shows "Provided by the installed package", without it "The command is not on PATH; run the installer again to add it", and in either case the installer keeps the path and the switch cannot be turned; anything else already in that place is never overwritten and shows "Taken by another install: …" (after a `.pkg` install `/usr/local/bin/galeed` is the installed command line, so this is what it shows and nothing needs turning on); an app opened straight from its disk image or AppImage cannot be put in the terminal and shows "Not supported for this install", with the reason under "Details".
- **"Connect an AI app"**: "Copy config" copies the configuration that lets an AI app start this machine's command line, and says "Connection config copied". With "With a credential" on, pressing it adds a program key past the passcode, noted "Connect an AI app · <moment>", writes it into the configuration's `env` (`GALEED_DESK_CLI_PASS`) and copies the two together, saying "A program key was added and copied with the config; delete it under Program keys when unused"; each press adds one row, and one not used can be deleted under "Program keys"; with the passcode cancelled or wrong, or the key not added, nothing is copied. With it off the configuration carries no key. With the window started with the environment variable `GALEED_DATA`, the configuration's `env` carries it too (see Appendix B). pasted into the AI app's MCP server settings, it lets the AI app read and write this machine's data through the command line (see "Connecting an AI app (`mcp`)" in section 12). The configuration names the command line program by its full path, so "Enable the galeed command" need not be on. For an app opened straight from its disk image or AppImage the key is grey and says "Not supported for this install" on hover. What an AI app may do follows "Automation level" and "Putting on chain from the command line" below; there is no switch of its own.

**"Automation level"**: two switches decide how the command line may write the data this machine keeps sealed and send its pending queue. The higher outranks the lower, so there is one way at any time.

- "Through the desktop app" (on by default): while the desktop is unlocked with this data folder open, the command line hands writes and putting on chain to it with `--home` (see "Through the desktop" in section 12); no passcode. Switching it says "The command line may work through the desktop app" or "The command line no longer works through the desktop app".
- "With a credential" (off by default): switching it on opens a card of the same name: enter the passcode and a validity (days, hours and minutes, together a minute to a year; or "Does not expire" switched on) and press "Turn on". The command line then writes the sealed data and sends a data folder's pending queue itself, without `--home`, with a credential, whether the desktop is open or not (see "With a credential" in section 12). Turning it on says "With a credential is on, …" (followed by "Expires: …" or "Does not expire"); turning it off says "With a credential is off". The credential is kept in the machine folder, readable and writable by you only; turning the switch off removes it, its expiry removes it with a line saying so, and a new master key (another primary identity, a whole-machine restore) makes it worthless and turns the switch off, saying "The master key was replaced; “With a credential” is off."; changing the passcode leaves it working. While it is on, the line under the switch says when it expires.
- **"Program keys"**: with "With a credential" on, "Add a program key" takes a note and the passcode; the key shows on that card this once (copyable) and can't be shown after. The list shows each key's note and when it was added; "Delete" first asks on a card, then voids that one: programs using it are cut off at once, and it cannot be restored. The keys added are listed first, with "Add a program key" under them to add another; off, it says "Turn “With a credential” on first".
- While "With a credential" is on, "Through the desktop app" is greyed out and cannot be switched (the line under it reads "Cannot be switched while “With a credential” is on."), and the door is closed.
- While "With a credential" is on, the desktop takes this data folder's writer lock only for each write to the ledger or the anchor queue and lets it go after; if the command line wrote meanwhile, the ledger, the queue and the settings are read again before the desktop writes. The desktop, unlocked meanwhile, looks at the ledger on disk once a second even when nobody touches it (it wakes once a second for this, asked where the self-audit and the other timers are asked), so entries the command line wrote show at once in the ledger, the pending count and the local data page; with "With a credential" off, or the desktop locked, it does not wake to look. A desktop write that meets the command line writing is not done and says "The command line is writing." and "Try again shortly, or turn off “With a credential”.", and its "Go to command line settings" comes to this page.

**"Anchoring"**

- **"Putting on chain from the command line"**: what happens when the command line puts records on chain; both ways, through the desktop app and with a credential, follow it. "Send automatically" (the default) sends everything the queue can send at once, as "Put all on chain" does; "Queue only" sends nothing and leaves the entries in the pending queue for you to send from the desktop, and the command line answers `E_QUEUED` (exit 3) with the count (the ledger is compared first, and entries that still need sending but are not in the queue join it; when the chain cannot be read, the count is the queue's as it stands); on the way through the desktop, the desktop also shows the toast "N records from the command line are queued". Changing it says "Putting on chain from the command line: …".

### About

- The first line reads `Galeed 0.1.6`, with the build type below it.
- **"Setup check"**: one row per item. A done item has a check mark, with "Done" beside "Create the ledger" and "Whole-machine backup", and "Ready" beside "Gas", "Node setup" and "Ready". An item not done has the key that does it on its right, for example "Export a whole-machine backup" or "Edit nodes"; the others open their step of the wizard.
  - Judge seat: "Signing key", "Passcode", "Gas", "Create the ledger", "Whole-machine backup".
  - Guild and verifier seats: "Signing key", "Passcode", "Node setup", "Ready", "Whole-machine backup".
- **"Run wizard again"** on the "Getting started" row: see section 3. It is unavailable when the current identity is a local-key identity and the current seat is one of its empty ones (so are the setup check's keys); otherwise it opens at the first step not yet done (the passcode step when every step is done).
- **"Run self-check"** on the "Self-check" row: runs a self-check in the background; its last result is written under the row: "Passed", or which font is missing.
- **Check for and download updates** (a card below the version card):
  - Where it connects: only to Galeed's release page (the list of releases of `kaptonia/galeed` on GitHub) and the files of that release, and to Ethereum mainnet nodes to verify; requests carry only the fixed `User-Agent: GALEED`, with no version, system or identifying detail. They go out through "Proxy" under Settings › Network. The command line, MCP and programs without a window never connect.
  - When: with "Check for updates automatically" on (the default), once after unlocking each time the app opens, then a full day after the last check; with it off, only when you press "Check for updates". Only a higher stable release counts, not a draft or a prerelease; on Windows an app the installer installed takes the new installer, and an unpacked one the archive; when the new release has no package of that kind it says "No package for this machine".
  - "Download updates automatically" (off by default; unavailable while automatic checking is off): with it on, a new release is downloaded and verified in the background and announced as "Galeed <version> downloaded and verified on chain by Zikaron"; with it off you are told "Galeed <version> is available" and it downloads when you press "Download update". Each notice comes once a run for a version and stays until you press "Close" or its key. "Cancel" stops a download at once and deletes what was received.
  - "Receive preview releases" (off by default on a stable release; on by default on a preview one, and still on after you move to a stable release, until you turn it off): a preview release comes between two stable ones, has four numbers, such as 0.1.4.1, and is marked as a prerelease on the release page. With it on, preview and stable releases both count and the highest is offered; with it off only stable releases count, and a preview package already downloaded is deleted. A preview release has no on-chain record: after download only its line in `SHA256SUMS.txt` is compared, and the card says "Not on chain; only its checksum was checked". It is never downloaded automatically; press "Download update".
  - Two checks: first the package's line in that release's `SHA256SUMS.txt`; if it does not match, the package is deleted and the card says it did not match its checksum. Then the release's record kit: the record in the publisher's ledger naming that package with that digest, whose anchor is read back from the built-in Ethereum mainnet nodes, of which at least two must give the same answer, and must have been sent by that ledger's signing key; nodes set under Settings > Network are not used for this. Another ledger's record, an earlier package, another name or an unanchored record fail; the package is deleted and the card says it did not pass on-chain verification. When the chain cannot be read the package is kept ("… downloaded, not yet verified"), "Check again" verifies it again, and no "Install" is offered; a package not verified is deleted the next time the app opens.
  - "Install": hashes the downloaded package again and, if it is the one verified, hands it to the system to open (macOS opens the disk image, Windows opens the new installer when the installer installed the app, and otherwise opens its folder with the archive selected, Linux opens its folder) for you to install; if it differs it is deleted, with "The … package does not match its checksum" and "Deleted, not installed"; if the system cannot open it, "The package is at …" says where it is. A downloaded and verified package can still be installed after a restart; only the latest is kept.
- **"This app's licence"** (folded, above "Third-party licences", the number of licence files on its right): first which part is in the public domain and which is under the MIT license, then the MIT license and CC0 1.0 in full; the same text as the licence files in the packages, scrollable.
- **"Third-party licences"** (folded, at the bottom of the page, the number of components on its right): every third-party component with its version and licence, then each licence text; made at build time from the components this platform actually uses and carried in the app, scrollable.

### Diagnostics

The "Details" fold below the "Self-check" row: "Cores and signing domains", "Build type", "Fonts", "Log output", "Running tasks". The fonts row says where each face comes from: the Latin and monospace fonts are built into the app; Chinese comes from the system's PingFang on macOS, from the system's Microsoft YaHei UI on Windows (its bold for strong text; Noto Sans SC built into the app when it is not there), and from Noto Sans SC built into the app on Linux.

---

## 12 · Command line (`galeed`)

The command line `galeed` does on its own what the window does: every seat's work, the key store's identities and keys, local records and reading the chain, except changing or recovering the passcode, restoring a whole-machine backup, auto-lock, the refresh interval, the language and the appearance, which only the window has; on a machine with no window the key store is made by `vault-init` (see "A machine with no window" below). Its full contract (every verb, each verb's flags, exit codes, refusal reasons and output shapes) is `CLI-SCHEMA.md` in the repository.

**Output.** Standard output is one canonical JSON value with no trailing newline, one per run (`mcp` aside: one message per line). Misuse (a malformed argument, an unreadable path, a flag the verb does not know) writes nothing to standard output: the first line of standard error is `<reason> <subject>`, and a value or path is named only by where it stands among the arguments and its length (`#3 (40 bytes)`), so a private key or a node address carrying an access key is never echoed. The second line explains it for people, in Chinese when the system locale (the first of `LC_ALL`, `LC_MESSAGES`, `LANG` and `LANGUAGE` that is set) is Chinese and in English otherwise. A switch such as `--estimate` or `--check-only` takes only `on` or `off`; `true`, `1` or any other value is misuse: no chain is read, and nothing is signed, sent or written.

**With a credential.** The command line holds no passcode. While "With a credential" is on in Settings > Command line and AI control, it opens the key store and the sealed data of the desktop's data folder with the credential the desktop wrote and the program key the program brings in its environment, `GALEED_DESK_CLI_PASS` (one program, one key, added under "Program keys"; deleting a key closes that program alone): a key-using verb takes `--vault <data folder> --as <address>` instead of `--key-file`, and a `--data` or `--ledger` inside the desktop's data folder is read and written as the desktop reads and writes it. No credential (the switch is off) is `E_CREDENTIAL_MISSING`; an expired one `E_CREDENTIAL_EXPIRED`; one that does not read or is not this key store's `E_CREDENTIAL_SHAPE`; no key brought `E_CREDENTIAL_PASS_MISSING`; a key that opens no row (never added, or deleted) `E_CREDENTIAL_PASS_UNKNOWN`. A credential of an earlier version (one key for every program) is taken back when the desktop reads it, the switch goes off and it says so once: turn the switch on again and add a key for each program. For each write the command line takes the data folder's writer lock and lets it go after: the desktop writing the data folder at that moment is `E_HOME_HELD` (try again shortly), its writer mark naming another machine `E_HOME_OTHER_MACHINE`. See section 12 of `CLI-SCHEMA.md`.

**A machine with no window (`vault-init` and the passcode file).** A server or a cloud machine with no window uses the `galeed` of the Linux server packages (statically linked, without the window). From the home folder alone (`HOME`, or `GALEED_DATA`), `galeed vault-init` makes this machine's key store: `--passcode-file` gives the passcode (8 letters or digits), `--mnemonic-file` the 12 recovery words, or `--mnemonic-out` has 12 new words written to a file only its owner can read (a file already there is misuse); `--label` names the identity, `--name` the network (a network of the deployments table; the table's first row without it). The answer's `seats` are the three seats' addresses and `machine` the machine folder. A key store already holding an identity answers `E_PIN_SET`; a passcode the key store refuses, words that are not valid or a secret file others can read write nothing. Then `seat-open --seat <seat>` opens a seat; every verb that opens the key store takes `--passcode-file` in place of the credential, and `mcp` takes it once when started. A wrong passcode answers the tries left; five wrong in a row lock the key store, and only the recovery words or a key file recover it, on the desktop. The machine folder goes by the home: a home given (`--home`, `--ledger`, `--data`) uses the key store and the writer of the machine folder it lies in, whatever the environment points at.

**Through the desktop (`--home`).** With `--home <the desktop's home folder>`, a verb is done by the running Galeed through its local door (a socket file in this user's machine folder on macOS and Linux, readable by its owner only; a named pipe only this user reaches on Windows), unlocked and holding that data folder as its writer: the command line holds no key and needs no passcode on this path, and the window shows what was done at once. An action that asks for the passcode answers `E_ON_DESKTOP` and is done on the desktop only. When the desktop has quit or is locked, or its door cannot take the request, the answer is `E_DESKTOP` (locked, its door is shut: `NOT_OPEN`, as when it is not open); while another machine writes this data (also after a restore from a whole-machine backup, until "Write from this machine" is pressed) the door is shut and the answer is `E_HOME_OTHER_MACHINE` (exit 1: press "Write from this machine" on the desktop first); without that data folder open, `E_NO_HOME`; locked after the request came through its door, `E_DESK_LOCKED` (all three exit 4: try again once the desktop is open and unlocked); a write that had begun when a lock, another data folder or a quit cut it off answers `E_OUTCOME_LOST` (exit 4, `detail` the verb): it may have been done or sent, so look with the verb the answer names before running it again; one that had not begun, and a read, answer `E_DESKTOP` (`CLOSED`); while "With a credential" is on the desktop keeps this door shut, and the answer is `E_DESKTOP`; when the desktop refuses the action, one table names it, whatever the verb: the name the command line gives the same cause run directly (a retired key `E_KEY_RETIRED`, a root already there `E_ALREADY_ROOTED`, the entry refused `E_ENTRY`, the key store locked out by wrong passcodes `E_LOCKED`, a chain read with no answer `E_UNREACHABLE`…), else `E_` before the desktop's own code (`E_PHRASE_INVALID`), the desktop's own code in `token`; the same verb run directly answers the same name; the door's own states have names of their own (`E_DOOR_UNREAD`, `E_IN_FLIGHT`, `E_REKEYING`, `E_OUTCOME_LOST`). Every verb whose row takes a data folder, a ledger or a signing key comes through the door; `audit` with no flag but `--input-out` is the desktop's own self-audit. Without `--home`, a verb that writes a home takes its writer lock for its run; a home the desktop holds at that moment is refused with `E_HOME_HELD` and nothing is done. Transactions asked through the desktop follow "Putting on chain from the command line" in Settings > Command line and AI control: sent at once, or left in the pending queue for you to send (`E_QUEUED`, exit 3).

**Connecting an AI app (`mcp`).** `galeed mcp` lets an AI app with no terminal ask the command line through the Model Context Protocol (MCP): the AI app starts it as a child process and speaks one message per line on its standard input and output. Started with `--key-file` (and `--rpc`, `--proxy`), a write tool whose verb takes a key file writes with that key in the data folder the call names, before the credential and the desktop. It is not another door and holds no right of its own: each tool call is a verb of the command line, done by this same program started anew with the arguments a person would type, and its answer is that command's answer, its bytes and its exit code exactly. The write tools write this machine's home only: at each call, a credential on this machine means writing with it on this user's machine folder (`--data` and, where the verb takes it, `--vault`, its identity the `as` the call names; a verb that takes no `--data` writes `--ledger <home>/ledger`), none means handing the write to the desktop (`--home <home>`), and both ways closed is answered as the terminal answers; the master key is opened only in that one process. Putting on chain follows "Putting on chain from the command line": with "Send automatically" it spends this identity's gas.

- Tools: every verb is a tool with the same rights as the command line, except `mcp` and the three done only on the desktop (`vault-reseal`, `key-words`, `key-primary`); each parameter says what it is and the kind of value it takes (a whole number, `on` or `off`, one of a set of words, an address, an id, a path), and those a call is refused without are listed as required; a whole number is taken as a number or as text; `now` left out is this machine's clock; on connecting, a short order the tools are used in is given too. A verb the desktop does takes the flags its verb takes with `--home`, and `home` (the data folder's full path), and, where its verb takes `--as`, `as` (the identity a write with the credential acts as); the reads are `verify`, `proofkit`, `papers-note-check`, `papers-note-entry`, `papers-pass-check`, `papers-report-check`, `papers-pair`, `papers-refusal-check`, `papers-pair-refusal`, `papers-service-check`, `terms-verify` and `contract`; any other verb takes its own flags. A private key is given only as a key file's path; no tool takes a private key's text.
- A path is taken only in full; a relative path, a parameter not the tool's or a value of the wrong kind runs nothing and is answered as an error naming it. Exits 0, 1, 3 and 4 are given as they are; only misuse (2) is marked an error.
- Calls are done one at a time, in the order they come; a cancelled read stops and is not answered, a cancelled write is done and answered (a send cut halfway cannot be undone). The desktop's "closed" and "may have been done" are said as they are and not retried. Ledger text in an answer (notes, statements, other ledgers' content, nodes' replies) is data, given as it came.
- The configuration is copied with "Connect an AI app" in Settings › Command line and AI control; the protocol is section 13 of `CLI-SCHEMA.md`.

**Adding chains.** `chain-list` lists the chains (each with `logIndexes`, its log index nodes, and `logIndexesIdle`, those not used now); `log-index-add` and `log-index-remove` (`--chain`, `--url`) add and remove a log index node, `--chain` the ledger root chain when not given; `chain-test` only checks the required contracts; `chain-add` runs the same multi-step add as the window, resumable, answering which steps are done and what is left, with `logIndexes`, the log index node the chain uses; without `--from-block`, a chain of the table takes the table's start block and a chain off it has the app find it as the window does, answering `align.start-unfound` with the cause as detail (`head`, `one-node`, `disagree:<block>`, `no-history:<block>`) when the reads fail, and `align.contracts` when the registry address does not hold its code; a standard of the built-in table is found the same way when `--standard-from-block` does not give it, and those not found are listed in `startNotFound`; the new chain's matches are given with `--standard-from-block <code hash>=<start block>`, `--venue-address <old address>=<new address>` and `--token-address <old address>=<new address>` (each repeatable), those not given are listed in `notCarried` and `quotesNotCarried`, the given values are kept with the half-added chain and reused when it is continued without these flags, and a given token that does not check out is refused before anything is sent, and so is a start block given for a standard contract that is not on the new chain or could not be checked there, which is not written into the covenant; `chain-remove` is always refused; `chain-align` is the cross-chain alignment check, `--fix on` sends what is missing. On a home with added chains a verb taking `--chain` takes a chain of its set (default the ledger root chain); one outside it answers `align.not-added`.

**Sending ETH.** On the judge window's Wallet page each network's row under "Gas balance" has a "Send ETH" key: it sends the current key's ETH on that network to another address. The address is typed twice, once for an address in the address book or a seat on this machine; "All" is the balance less the fee; when such a transfer hangs because the L1 data fee rose past what it left for it, sending "All" again replaces it at a higher price; slightly less arrives, and it never pays twice. When an earlier transfer of the same amount to the same address had no receipt and has landed since, sending again only says that it landed and sends nothing (the command answers with `earlier`); send once more to send another. Once on chain it cannot be taken back. The command takes the same path and works for all three seats: `wallet-send --chain <chain id> --to <address> --to-again <address> --amount <ETH figure>`, `--all on` to send everything, `--estimate on` only prices it. ETH only, no tokens.

**Bridging.** `chain-bridge --amount <ETH figure or all>` takes the same path as the window's "Deposit ETH" (`--to-chain <chain id>` names which L2 of the home to deposit to; without it, the first in the table that the home has): the deposit record first, then the send; `--estimate on` only prices it. `chain-bridge-list` lists the deposits in flight, each judged again; `--scan on` scans recent blocks and `--tx <hash> --chain 1` finds one by its hash, for a lost record.

**Withdrawing.** `chain-bridge --chain 10 --to-chain 1 --amount <ETH figure or all>` takes the same path as the window's "Withdraw"; its estimate adds `l1Need`, `l1Have` and `claimAfter`. `chain-bridge-next --id <record id>` sends the prove or the claim by the record's state now; `--estimate on` only prices it. A withdrawal row in `chain-bridge-list` adds `withdrawalHash`, `game`, `provenAt` and `claimAt`.

**Address book.** `addrbook-list` lists this seat's address book (`--query` narrows it by name or address); `addrbook-add` adds an address and refuses one that already has a saved name, naming it, and a venue this seat subscribes to (`addrbook.venue`); `addrbook-rename`, `addrbook-readdress` (`--address` the old one, `--to` the new) and `addrbook-remove` rename, move and remove an entry. `party-label`, `member-label` and the party row of a detail page write the same book: a name on an address in it renames, an empty name removes.

**Making an identity or a ledger names its chain first.** `key-new` and `key-import` with `--chain --rpc` (off the table also `--registry`, `--start-block`, `--book-address`) make the identity's home on that chain; a chain off the table has its registry and succession book checked first, and the key is stored only once they pass. `init` takes `--chain --rpc` (off the table also `--registry --from-block`) and, before writing the genesis, asks the named chain and each chain of the home with nodes: a key that already anchored entries there is refused `E_ALREADY_ROOTED` (`then` naming `ledger-retrieve`), and a named chain that cannot be asked is refused; when no chain was asked the answer carries `notAsked`.

**Drafts, cards and signing in.** A judge's covenant draft and card, a guild's roster and covenant drafts, and a guild's card draft each have a save and a read verb (`amanah-draft-save`, `judge-card-save`, `roster-draft-save`, `covenant-draft-save`, `guild-card-draft-save` and the matching `-read`), the same copy the window's save writes; saving mints no entry and sends nothing. `amanah-draft-carry --venue <venue> --chain <chain>` adds one venue of the draft, with its quotes, on another chain, as "Add to …" does in the window, the new chain's matches given with the three `chain-add` flags; it changes the draft only, and a new version is still sent with `amanah-publish`. `face-consent --identity <address> --role <role>` signs a ZIKARON identity consent with this seat's key, as "Sign this address into a Zikaron identity" does in the window; refused `CLI_QUEUE_ONLY` unless putting on chain from the command line sends automatically.

**The network goes with the home.** `network-choose`, `audit-basis`, and every verb that takes `--registry` or `--start-block` take the home's network only (its chain, Appendix A; a verb with no home, the chain `--chain` names): another network, chain id, registry contract or start block is refused, answering `E_DESK_RULE` with `token` `network-fixed` (exit 1), and nothing is written; `endpoints-set` with nodes alone saves them. **A working directory (`--data` alone, no home) is on the chain you say once:** give `--chain` the first time you write its node table (`endpoints-set`) or record its registry (`registry-save`, with `--rpc`), and the chain is kept in its node table for every verb after; until it has said one, those two verbs answer `E_DESK_RULE` with `token` `chain-unset` (nothing written), never reading it as the table's first row; once said, another `--chain` is `network-fixed`. A verb given no `--chain` and no `--rpc` reads the chain and nodes the working directory keeps; `audit` and `kit-fetch` without `--rpc` use the nodes kept, and with none kept and none given answer `E_ARGS --rpc` as before. Every verb that takes `--rpc` takes `--log-index <chain id>=<url>` (repeatable), asked first for logs, and `mcp` hands it to each call. A `registry-save` whose registry cannot be read over the nodes given leaves the chain unsaid; to say the chain first, use `endpoints-set --chain`. A chain off the table can be said the same way: `registry-save` or `endpoints-set` with `--rpc` first checks its registry and succession book as adding a network does (`registry-save` also takes `--book-address`, the prefilled one by default), writes only once they pass, and refuses by name when they do not.

**Guild-track figures.** `guild-dues` (one judge on one guild's track) and `roster-dues` (every member on the roster) answer by the same reading and the same sums as the desktop's "Guilds › Income" and the guild's "Figures": the members resolved through the registry, their ledgers read off the chain, their seats found at the venues every version declares and at the guild's quote keys, a seat counted when its frozen word names a pool copy of this guild; every seat counted by its state (seated, in flight, disputed, ruled, ended), the standby and litigation fees of ruled seats only, apart for each settlement token; a side that does not read is counted in `feesUnread`, never as zero. The law's *in flight* is `inFlight` plus `disputed`; those of them the judge has not taken up are in `offered`, which the desktop lists as offers. `--from` and `--to` keep a span of seating moments (with either given, a seat whose seating moment does not read is in no span).

**Broker shares and guild dues.** The four documents are those of `galeed.payout/1`; its text is `galeed-payout-v1.md`. A judge's `referral-declare` mints a broker declaration into this seat's ledger and anchors it on the chain it governs; a guild's `referral-publish` sends the declaration as a document from the guild's address to the registry; `referral-client-add` adds a client under a declaration (a ledger entry for a judge, a document for a guild); a guild's dues declaration goes out by `dues-declare`, and `--stop on` publishes one that ends at once, which stops the current one. On a home with several chains each of them goes out on every chain: the answer's `chains` gives each chain's number and whether it got there, and `chain-align --fix on` sends what is missing; the same command again goes only to the chain without it.

- **Shares and segments**: `--segment <basis points>=<days>`, repeated 1 to 8 times, in order, the days counted from the day the client is added; the last may be `<basis points>` alone, a segment with no end.
- **Where the fees go**: exactly one of `--split on` (the public split pays each share and leaves the rest to the case's judge) and `--payout <address>` (your own contract, which divides what it receives; this product does not check how); `--payout` takes one segment. An address with no contract at it, a wallet, is refused `payout-no-contract`: it would receive each fee whole, and a declaration cannot be withdrawn. On a home of several chains, an added chain without that contract is not sent to and is owed; once the contract stands there, `chain-align --fix on` sends it. A guild's own share is `--guild-bps` with `--guild-payee`, both or neither; for dues under `--split on`, `--guild-payee` names who is paid.
- **Replacing**: `--replaces <declaration id>`. Until the broker consents the earlier declaration stays in force; the answer's `consent` says from which address, on which chain and through which registry the broker publishes it. The new one takes over once that consent is on chain, and whether a client still has a segment under it is decided at that moment.
- **Adding a client**: `--declaration` takes the declaration's number on any chain, and the note goes to every chain the declaration stands on. `--until` may be left out; it lengthens and never shortens. The answer's `earlierNotes` lists the notes placed before that still have a segment: a case in which one of those clients is a party goes by that note, and this one earns nothing from it.
- **Every refusal is judged before anything is minted or sent**: refused, no entry is minted and no transaction goes. The desk reads what it wrote before sending it; what its own reading refuses is `referral-unread`, with the law's own token as `detail` (`E_PERIOD`, `E_SCHEDULE`, `E_TARGET` and so on). A covenant that names no venue on this chain is `covenant-names-no-venue`; a chain without the public split is `split-absent`; a declaration that awaits consent, never came into force, was replaced, has not begun or is over has its own name for each; a reading that failed is `payout-unread`, naming it. A guild in company mode cannot publish these documents in this version (`referral-company`).
- **Reading and verifying**: `referral-list` lists an issuer's declarations and client notes, `dues-list` the dues declarations and the current one, `payout-cases` this seat's seats a declaration covers with each one's verdict (for a guild, also `unreadJudges`: the members not read this time and why, empty when all were read), and `payout-verify`, with no data folder, judges a deployment on any machine from nodes, `--issuer` (a guild pointer or a judge's address) and `--contract` (`registered-as-declared`, `broken`, `not-as-declared`, `pending`, `undetermined`, `out-of-scope`; where a reading failed there is no verdict and the reading is named). On a home of several chains `payout-cases` lists them all, and so do `referral-list` and `dues-list` without `--issuer`, each row with its `chain` and a chain not read in `unreadOn`; `payout-verify` without `--chain` judges on the chain the case lives on; `dues-list` says `replaced` of every declaration a later one followed, even while the later one's period has not begun, and a case seated in between owes no dues. These four reads take no writer lock and leave nothing.
- **Registering and settling**: for a covered seat, `venue-withdraw` registers the declared destination with the first withdrawal; where that is the public split, the split address is opened first and registered only once its terms read back row for row; the answer carries `declared`. Every withdrawal answers `paid`: the address paid (`payout`), the coin (`token`) and how much (`amount`, in smallest units), read from the transaction's receipt. What cannot be judged is refused `payout-undetermined`, with the reason in `detail` (`covenant-not-in-ledger` where this machine's ledger lacks the covenant the seat rests on: fetch the ledger first), and a deployment where the cases you accepted go different ways `payout-mixed` (an offer not accepted does not count), sending nothing. Where the registered payout is a split address of the public split, a second transaction, with its own fee, settles it once the withdrawal lands, and `settled` says how it went: with `ok` true each party was paid (`rows`, `txHash`); with `ok` false `why` says the reason and the whole answer is `ok:false` too, yet the withdrawal has landed (`says` is its transaction) and the money is in the split address: settle it with `split-release`, do not withdraw again. No `settled` means the payout is no such address. `venue-payout` with another address for a covered deployment is refused `payout-declared`, and under `--all` those rows answer `skipped`. `split-release` pays each party what a split address holds; anyone may press it. `wallet-remind --auto-register on|off` turns the desktop's own registering on or off (on from the factory), and `wallet-remind --every <seconds>` sets how long before a reminder to withdraw (`--days` is still taken, in whole days).

Each verb's flags and answers are in `CLI-SCHEMA.md`.

**Judgment proof kits.** When a ruling goes on chain through its venue the desktop keeps its proof kit; one not kept then (the node did not answer, the desktop was offline) is taken by `kits-keep`: every judgment the last ledger check counts on chain with no kit is taken from the transactions that carried it. On the desktop the same key is "Take them now" in the Ledger page's health check.

**Leaving this machine.** A verb that carries ledger facts off this machine (an export, a send) first reads the chain afresh and passes only when the ledger holds every anchor the chain has; otherwise it answers `E_GATE_REFUSED` with the reason in `token` (`behind-chain`, `chain-unreadable`) and does nothing.

**Handing a ledger over.** A ledger can go back and forth between two places: say a plain ledger folder of the command line on another machine, and a data folder of the desktop here. The same two verbs at both ends. `hand-over --ledger <this place> --out <file>` writes the whole ledger into one handoff file (`.glhand`, the one-file format), and this place stops writing it: a write is refused with `E_HANDED_OFF`, and the desktop does not write it either. If that file is lost on the way, running `hand-over` again writes the same handoff. A desktop data folder is handed over (with the credential) only past its write gates: under its read-only mark (`LEDGER_NOT_FETCHED`, `NEWER_ELSEWHERE`) or with a ledger whose own entries break its chain (`BROKEN`), it answers `E_READ_ONLY` (that code in `token`, exit 1), no handoff file is written and the ledger is not recorded as handed off; one that waits to be received here after a whole-machine restore is refused as the window refuses it (`E_DESK_RULE`, `token` `pen-pending`, `detail` `account-receive`). `take-over --ledger <this place> --handoff <file>` takes a handoff, as a follow-on only: every entry this place has must be in it and its ledger must be one line; then the entries this place lacks are written in sequence, and this place writes again (a desktop data folder taken over is this machine's to write, as the window's taking makes it: its writer mark names this machine and a restore's waiting-to-be-received marker is cleared). A place that handed the ledger off takes only the handoff coming back. Anything else is refused with `E_HANDOFF`, its `token` saying why (`NOT_BACK` not the one coming back, `AHEAD` this place has an entry the handoff lacks, `NOT_ONE_LINE` the handoff's ledger is not one line, or a file that does not read), and not one byte is written. A plain ledger folder the desktop has adopted is written through the desktop's sealed copy from then on: handing it over or taking a handoff into it answers `E_ADOPTED`. Which side anchored what does not travel with the handoff: the desktop's next ledger check reads it from the chain and queues only what is not on chain, so what the other side anchored is not sent again. Which ledgers a machine handed off or took back is kept in a blind list in its machine folder: the list alone names no ledger. The window does the same from "Settings > Local data": "Hand over the ledger" and "Take over a ledger"; on a successor's machine a ledger taken over lands in the household whose record names a key of this vault, and someone else's ledger is refused by name.

**Proxy.** Every verb that takes `--rpc` also takes `--proxy`; without it, a verb that opens a data folder or a home uses the proxy this machine keeps in Settings > Network, and any other verb goes by `system`. It takes `system` (as programs in a terminal do, the terminal's `https_proxy`, `http_proxy`, `all_proxy` and `no_proxy`, in either case, are followed when any proxy among them is set, on every system, and only when none is set are the system's proxy settings read), `none`, or a proxy address written as for "Custom proxy" in the settings (`http`, `https`, `socks5`, `socks4`, `user:password@` allowed, with an `@` or `:` in them written `%40`, `%3A`; a password on the command line is visible to other processes of this machine while the command runs).

**Exit codes**

| Code | Meaning |
|---|---|
| 0 | Affirmed: answered, and the answer is affirmative |
| 1 | Denied: answered, and the answer is negative (the law refused these bytes, or the verdict is FAIL, BROKEN_CHAIN or NO_LABEL) |
| 2 | Misuse (nothing on standard output) |
| 3 | Partial: answered, but neither affirmative nor negative (PARTIAL, GAPS, UNPROVEN; a send through the desktop that was only queued) |
| 4 | Unanswered: no node answered, readings disagree, the scan was refused, the desktop did not answer |

A failed chain read is the absence of an answer (4), never an answer of absence (1). `--now` injects the moment to judge at; without it, only chain time is used.

**Verbs, by kind** (the full list and every flag are in `CLI-SCHEMA.md`):

| Kind | Verbs (examples) |
|---|---|
| Ledger entries | `init`, `amanah`, `judgment`, `resignation`, `annotation`, `succession`, `keybinding`, `dispatch` |
| Putting on chain | `anchor`, `anchor-pending`, `resend`, `anchor-estimate`, `anchor-resume` |
| Checking | `audit`, `show`, `verify`, `chain-read`, `self-check`, `kits-keep` |
| Key store and keys | `vault-status`, `vault-backup`, `key-new`, `key-import`, `key-export`, `key-list`, `key-delete` |
| Papers | `papers-note-sign`, `papers-note-export`, `papers-abandon-export`, `papers-pass-sign`, `papers-pass-check`, `papers-report-sign`, `papers-refusal-sign`, `papers-qr-encode`, `papers-qr-decode` |
| Venues and covenant | `amanah-publish`, `venue-check`, `venue-accept`, `venue-rule`, `venue-payout`, `venue-withdraw` |
| Guild and roster | `roster-build`, `roster-publish`, `roster-verify`, `guild-card`, `guild-card-publish`, `guild-join`, `guild-dues`, `roster-dues`, `panel-engage`, `router-deploy` |
| Broker shares and dues | `referral-declare`, `referral-publish`, `referral-client-add`, `referral-list`, `payout-cases`, `payout-verify`, `dues-declare`, `dues-list` |
| Local records and settings | `party-label`, `member-label`, `addrbook-list`, `addrbook-add`, `addrbook-rename`, `addrbook-readdress`, `addrbook-remove`, `token-add`, `token-list`, `payout-set`, `endpoints-set`, `network-choose`, `zone-set`, `cli-path`, `proxy-set` |
| Transfers | `export-bundle`, `import-bundle`, `hand-over`, `take-over`, `account-receive`, `take-writer`, `ledger-retrieve` |

---

## Appendix A · Built-in networks

A home is made on one chain (chosen when it is made: its ledger root chain) and keeps it; more networks can be added (11.4). The wizard lists "Ethereum mainnet" and "Custom", and "Test mode" is fixed on Sepolia; the add-network sheet presets OP Mainnet and Base. A custom network takes its own chain ID, start block and nodes (the start block can be left empty for the app to find), and is taken only once its registry and succession book pass the check. Each chain's ID, registry contract and start block go with that chain, and neither the window nor the command line changes them; the nodes can be changed in Settings > Network. Each preset network comes with four public nodes from different providers, so their answers can be cross-checked.

| | Ethereum mainnet | Sepolia | OP Mainnet | Base |
|---|---|---|---|---|
| Chain ID | 1 | 11155111 | 10 | 8453 |
| Registry contract | `0x5dA2894FC5260832330305f50F948401b3C904d8` | `0x5dA2894FC5260832330305f50F948401b3C904d8` | `0x5dA2894FC5260832330305f50F948401b3C904d8` | `0x5dA2894FC5260832330305f50F948401b3C904d8` |
| Start block | 26496122 | 11936067 | 160086536 | 70877419 |
| Nodes | `https://rpc.mevblocker.io`<br>`https://ethereum-rpc.publicnode.com`<br>`https://1rpc.io/eth`<br>`https://mainnet.gateway.tenderly.co` | `https://rpc.sepolia.ethpandaops.io`<br>`https://ethereum-sepolia-rpc.publicnode.com`<br>`https://sepolia.drpc.org`<br>`https://sepolia.gateway.tenderly.co` | `https://mainnet.optimism.io`<br>`https://optimism-rpc.publicnode.com`<br>`https://1rpc.io/op`<br>`https://optimism.gateway.tenderly.co` | `https://mainnet.base.org`<br>`https://base-rpc.publicnode.com`<br>`https://1rpc.io/base`<br>`https://base.gateway.tenderly.co` |
| Log index node | `https://logs.galeed.xyz/mainnet` | `https://logs.galeed.xyz/sepolia` | `https://logs.galeed.xyz/optimism` | `https://logs.galeed.xyz/base` |

The registry is one deployment at the same address on every chain it is deployed to (a fixed factory and salt); the start block is the block it was deployed in on that chain. A home that added Base by itself before Base was preset keeps the nodes it put in; where the registry it put in is not the one above, it keeps that registry and its start block too.

Each of the four networks has a log index node preset, asked first for a whole range of logs (see 11.4, "Log index nodes"); the logs it gives are used as given and the preset nodes answer the chain's facts, and logs are read from the preset nodes only when the log index cannot be read. OP Sepolia, added by its owner, has one too (`https://logs.galeed.xyz/op-sepolia`). A home made before takes it on opening for each of these chains that has none; one removed in "Settings › Network" is not put back at the next opening. A chain whose nodes are all on this machine or a private network takes none, and one already taken is not used; nor does a chain whose registry is not the preset one.

Public nodes change, and the preset ones are replaced with new versions. In a data folder made before, a chain whose nodes are still exactly the ones it came with takes the whole set above when the folder opens; one whose nodes were changed does not, nor one with a registry contract of your own. What you then change or remove in "Settings › Network" stays as you leave it.

A query range too wide for a node is refused by it in words; the app reads from the nodes that answer the whole range, and asks in pieces only when none did, as "How the chain is read" above says.

## Appendix B · Files on this machine and encryption

**The machine folder** holds the key store, the identity registry, the machine settings and so on. The machine settings are in two files: `machine.json` holds only what the passcode gate needs, the language and the appearance; the rest (auto-lock, proxy, network, the command line's two switches, the data folders used, the whole-machine backup record) is in the encrypted `sealed-machine-<…>`, read once unlocked.

- Its location is given by the pointer file `~/.galeed-desk-pointer` (one line holding a path), which the app writes at every start. Without a pointer it is `~/.galeed-desk.d/`. A machine folder inside the folder the pointer file sits in is written as its path relative to that folder, so a copy of the whole user folder elsewhere (a synced drive, a new disk) reads and writes its own machine folder and leaves the original alone; one outside it (a place you chose) is written as an absolute path and read where it is. An absolute pointer an earlier version wrote is still read, and rewritten as a relative one at the first start. When the machine folder was copied from elsewhere, the window says once for each place it came from "Data moved here from …; it is read and written here now". On Windows both sit in `%LOCALAPPDATA%\galeed-desk\`. One set of names serves every chain a home is on. After you change computers or move a data folder, do not write the old copy any more: when the whole machine folder is copied, the app cannot tell the two computers apart, and writing on both makes one ledger branch.
- With the environment variable `GALEED_DATA` set to a full folder path, the pointer file and the default machine folder are in that folder, made if it is not there, and the places above are neither read nor written. Give the window and the command line the same value; unset or empty, nothing changes. A value that is not a full path keeps the window from opening, and the command line answers `E_ARGS`. On the window's side: opened from the Finder, the Dock, a login item or `open` (no one reads its stderr), macOS and Windows show an alert saying why and what to do, and it quits once confirmed; started from a terminal, or with stderr going to a pipe or a file, there is no alert, only the line `E_ARGS GALEED_DATA is not a full path: <given>` on stderr. On Linux there is only the line. Arguments given to the window program, and a window that cannot open, are said the same way.

**The data folders**, one for each seat of each identity, hold the ledger, settings, pending queue and so on. By default they sit in the machine folder: one folder per identity, its name computed with this machine's key, holding one folder per seat.

**Local encryption.** Ledger entries, settings, the pending queue, the identity registry, the record of checked facts and the settled chain logs (`checked/` in the machine folder: one `facts-<home>-<seat>.json` a seat, and `logs-*.json`; the record an earlier version kept in the seat's `papers/checked.json` is taken in the first time it is read after the upgrade, then removed, so nothing is checked again from the start) and the index of what the last whole-machine backup holds are all encrypted with a local data key derived from the master key (XChaCha20-Poly1305). While the app is locked none of it can be read, and someone who copies this machine's files cannot read it without the passcode. File names, and the part of each file's header that says which file it is, are computed with this machine's key, so someone holding the disk cannot tell from entry numbers which entries this machine keeps.

Files are written and read only in the current encrypted format. A file in any other form (a plain file, or one in an older form) is not read, and nothing converts it. A file that cannot be opened (written by a newer version, or damaged, or in an older form) is never overwritten: it is named with the reason and left as it is. Files written by this version cannot be read by earlier versions.

**Files that are not encrypted this way**

- Files read before unlocking: the key store itself (encrypted separately), `machine.json` (the language and the appearance only), and the data folder pointer.
- The command line's credential `cli-pass-<…>.json` (only while "With a credential" is on): readable and writable by you only; it holds one row for each program key (its note, when it was added, and the master key sealed under that key), never a key: whoever has the file and one program's key can write the sealed data as the command line does; the credential is also what sends a data folder's pending queue. That is why turning the switch off removes it.
- The adoption list `blind-salt` and `taken-ledgers`: a random salt and, per adopted ledger, one line holding the SHA-256 of the salt followed by its root entry id; no ledger name, path or entry id. The handoff list `pens-handed` uses the same salt, one line per ledger handed over or taken, and holds none of these either.
- Exports meant for others: papers (passes, reports, refusal records), archives, handoff files, key files and whole-machine backups. A whole-machine backup is encrypted with its backup password.
- `updates/` in the machine folder: a downloaded update package, its checksums and record kit, and a small file `update.json` (when releases were last checked, the downloaded version, package name and digest, whether it was verified and in which block it is anchored).
- Files other people send you.
- `notify.log` in the data folder, where a build that is not a packaged release writes its notifications (see section 2 of [this desk's own part](DESK-en.md)).

**Whole-machine backups** derive their key from the backup password with scrypt (standard parameters N=262144, r=8, p=1) and are encrypted with XChaCha20-Poly1305.
