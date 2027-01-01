# Galeed User Manual · This desk's own part

The user manual (`MANUAL-en.md`) describes what Galeed shares with the other desks of its family: installing, getting set up, the window, the passcode, the settings, the command line and the files on this machine. This part describes what is this desk's own: its concepts, one package with a ledger root chain per home, its three seats and their pages, its notifications and its own settings. Its sections carry the manual's numbers, so section 7 here is where the manual's section 7 points.

---

## 1 · Concepts

**Identity.** An identity is a set of signing keys. There are two kinds:

- **Recovery-phrase identity**: derived from 12 recovery words. It has one key for each of the three seats.
- **Local-key identity**: an imported private key or key file. It fills only the one seat chosen when it was imported.

**Three seats.** Every identity has a "Judge" seat, a "Guild" seat and a "Verifier" seat. You switch between them at the top of the sidebar. Each seat has its own key, address and data folder.

- **Judge**: publishes a covenant, takes cases from the venues that covenant declares, rules on them, and dispatches tasks to verifiers.
- **Guild**: publishes the roster of its judges, reviews members and engages panels for venues.
- **Verifier**: takes the tasks judges dispatch, issues exit passes, writes and signs reports, and serves the guilds that subscribe to it.

A recovery-phrase identity derives its seat keys from the 12 words; the three addresses differ, and each seat that sends transactions needs a little gas. Each identity records the network it chose, shared by its seats.

**Ledger.** Each seat has its own ledger: a chain of signed entries that can only be appended to. Old entries are never changed or removed. The first entry is "Create the ledger" (`genesis`), the ledger's one and only root. Entry types of the `galeed/1` law:

| Type | What it is |
|---|---|
| `genesis` | The root of the ledger |
| `amanah` | The seat's covenant, published: the rules a judge works under (venues, fees, terms, text) |
| `judgment` | A ruling on a case |
| `resignation` | The seat declines a subject it was named for |
| `annotation` | A note about an earlier entry, or about the ledger |
| `succession` | The seat changes hands (a key change or a handover) |
| `keybinding` | The seat names the key that evidence is encrypted to |

**Putting on chain (anchoring).** New entries wait in the pending queue until a transaction to this desk's registry contract on each chain of the home carries them; after that they are on chain. On each chain the whole queue can go out at once for the cost of a single transaction; a chain that cannot be sent to for now is only owed on that chain. Once an entry is on chain, anyone can check against the chain that the ledger held it at that moment.

**Venues and cases.** A venue is a contract on chain where parties file cases. The covenant says which venues a judge serves and on what fees; a case at such a venue is read from the chain, and the judge's ruling goes back to it.

**Papers.** The verifier seat signs papers under the `galeed.papers/1` law: a dispatch note received from a judge, an exit pass, a report, a refusal record. An exit pass carries a code that anyone can check with "Check a pass", before unlocking and without an identity.

**Exports.** Whenever a file is written (a dispatch note, a withdrawal, a refusal record, a pass, a report pack, the procedure table, an invitation, an accession request), the notice names the file and its folder, with "Copy path" beside it.

**Local encryption.** All local data is encrypted under one master key, and the master key is opened by an 8-character passcode. While the app is locked, none of the local data can be read.

**Primary identity.** The first identity created on a machine is its primary identity by default; another can be made primary later in Settings > Identity key. Only the primary identity's recovery phrase or key file can reset a forgotten passcode (see section 5).

---

## 2 · Installation: one package, a ledger root chain per home

**One package.** There is one package for every chain. Each home is made on a ledger root chain chosen when it is made (in the first-run wizard's seat step or on the new-identity and import sheets: Ethereum mainnet, a custom network, or Sepolia in test mode) and stays on it; later, Settings > Network can add networks, the home's set is carried over, and from then on every chain is read and published together (manual 11.4). One machine can hold homes on different chains, each of its own identity.

**Notifications.** The packaged desk says alerts through the system's own notifications. A build made any other way (from source with `cargo build`, for tests and checks) writes them to `notify.log` in the data folder instead, or to the file `GALEED_DESK_NOTIFY_FILE` names.

---

## 3 · Opening the other seats

Clicking a seat not yet opened in the seat segment of the left column does not go straight in: it switches to that seat and opens a short wizard, laid out like the first-run wizard but headed "Opening a seat", with two pages: open the seat (the judge creates its ledger; the guild and the verifier confirm the opening card, as in step 4 of the first-run wizard) and add gas (gas may be left for "Later"). "Exit setup" returns you to the seat you came from. Once opened, the toast reads "Seat opened; remaining items are in Settings > About", and clicking the seat goes straight in. On the command line, `seat-open --seat <seat>` runs the same opening.

---

## 6 · Judge: a full walkthrough

**Judge seat** (choose "Judge" at the top of the sidebar):

1. Finish the wizard: passcode, seat, identity, "Create the judge ledger" (required for the judge seat), gas, backup. The network is chosen in the seat step (see "Getting set up" in the manual).
2. "Covenant" > "Venue": declare the venues you serve ("Add" on a preset venue under "Add venue", or switch on "Add a custom venue" and choose address item or standard item under "Type"), then set "Acceptance", "Fees" and "Text".
3. "Covenant" > "Publish": "Publish version N" takes four steps: 1 · Create version (an `amanah` entry), 2 · Anchor, 3 · Build the judge document, 4 · Publish the judge document (sent to the registry contract, offering this version; "New cases use this version; publishing cannot be undone"). One confirmation runs the four in turn, anchoring and publishing each sending one transaction; a step that fails stops there, and pressing again goes on from that step.
4. "Ledger": "Put all on chain" sends whatever waits in the pending queue in one transaction per chain. Under "Ledger check", "Receiving binding": "Publish receiving binding" opens a sheet that names the chain, the number of sends and the fee, then writes this seat's receiving key into the ledger and anchors it, so that parties and verifiers can seal evidence to you. "Export audit input" hands the verifier the very input the ledger check read. An anchored entry's detail offers "Fetch the proof again", and a ruling's "Export ruling".
5. "Case": cases filed at your venues are read from the chain. A case that needs your ruling shows on "Verdicts".
6. "Verdicts": write the ruling and send it; it is written into the ledger as a `judgment` entry.
7. "Tools" > "Verifier": invite verifiers and write the bench, so that tasks can be dispatched to them ("Dispatch a verifier" on "Case").
8. "Wallet": withdraw what the venues owe you, to your payout address.

---

## 7 · Judge pages

#### Home (Judge)

- The tiles: "Awaiting ruling", "Pending" (entries the chain has not counted yet, and entries on one chain that still wait for another; "—" with "Not checked against the chain: connect to check the ledger" while the ledger was not checked and nothing waits in the queue, "All anchored" only once every entry is counted and the queue is empty), "Cases in progress", "Withdrawable" and "Current fees". A figure that needs the chain reads "—" with "Chain not read" until the chain is read. With no case in progress and offers waiting, that tile reads "Offers" with their count, and pressing it opens that tab of the cases page.
- "Open cases" lists the cases in progress, or the offers when there are offers and no case in progress ("Case", "Deadline", "Amount", "Stage"), with the venue and the seat under each case as on the "Cases" page.
- "Recent records" lists the newest ledger entries; "Not on chain" marks those still pending.

### Cases

The toolbar holds the case filter ("Offers", "In progress" and "Ended", each with its count) and "Refresh"; "Dispatch a verifier" is on the page of a case in dispute. An offer whose time has passed is listed under "Ended" as "Expired" and can no longer be accepted.

- Search by party, address or case ID ("Search parties, addresses or case IDs"), with the two date fields for the anchor time.
- The table lists "Party", "Anchored at", "Deadline", "Amount" and "Status". Before the chain is read it says "Chain not read". When a network was not read this time, its cases stay listed as last read, and the page says so; they are not taken for gone. Under the party stands the venue's name; one MIKNAH contract can take several rows, each marked "Standing seat" or the "Claim" it is (the number is the seat's), with "Deposit and bond" or "Claimed" under its amount. The standing seat says how many claims wait for a ruling. A seat whose locked quote is not the one you published brings no reminder until you accept it; after that its page and its reminders say so.
- "Subscribed venues" lists the venues the covenant declares ("No venue declared in the covenant" when there are none).
- After a key change is declared and before the new key takes it up, the page is headed "This address declared; … has yet to take it up" and this key works as before. Once taken up, the old key's pages are headed "Retired · key in office …" and nothing can be signed with it; a verifier's dispatches not finished are counted there and finished on this computer.
- "Subscribed venues" lists the venues whose cases are read.
- A case's parties: on a standard this app knows (by the contract's code; ERAVON and MIKNAH now) they are listed by role. ERAVON: "Buyer key", "Seller key", "Seller deposit vault", "Buyer payout", "Seller payout"; MIKNAH: "Provider key", "Payer key", "Provider payout", "Provider vault", "Payer vault". At another venue it says "Party · role not read".
- "Venue data": a case page has this group only where the version of the covenant its seat rests on declares data of the venue; it is read again from the chain with every reading of the cases. MIKNAH lists "Periods settled", "Period fee", "Standby reserve" and "Standby fee this period"; a venue this app does not know is listed by the names and types in the covenant. A figure that could not be read says why, never zero.
- The confirmation card of stepping down lists "How the case money is split": on the ERAVON standard the figures are computed from the frozen quote and the case's phase, marked "Computed by the ERAVON standard from the frozen quote; the contract's own figures prevail". Before a dispute the case's phase comes from the data the covenant declares; where the covenant a seat rests on declares none (none published with 0.1.5 or earlier does), it says "By the venue's own rules", as at another venue. Change and save the covenant once and publish a new version, and the cases taken after that have the figures. On MIKNAH, resigning any seat leaves the whole contract, and the card lists the "Seats left" instead.
- Only a seat its contract answers for is a case: an account someone made with the same code, with a log that names you, is no case and does not count as unread.
- "Dispatch a verifier": the dispatch page is that case's (back and forward land on it), pick or type the verifier (a party to the case says "This address is a party to the case" and the sign key stays grey), fill in the "Procedure hash" or "Import procedure table" to read the table the verifier exported and pick a row, set the deadline; where the rules list no verifier, a "Guild pointer" takes them from the guild's roster; where this seat has no usable receiving binding, the reason shows above the sign key and "Go to receiving binding" opens that section under "Ledger check", while signing goes on as before; once signed, "Export dispatch note" and "Export audit input" hand them to the verifier, the key that writes on chain last in that row; once a note is signed, "Dispatch again" is there. Below, "Notes signed for this case" lists each from the disk ("Signed, no entry yet", "Entry made, not on chain", "On chain"); a row not on chain is taken up from where it stands, and the page above shows that note's own time limit and scope.

### Case messages

The case page has three tabs, Overview, Evidence and Messages. Messages holds the case's conversation: one line for everyone (the parties and the judge), and one private line between each party and the judge (labelled with the party's role; "Provider" and "Payer" on MIKNAH). It works at every venue whose contract names its parties' roles; at one that does not it says "This case's venue does not support case messages". Messages a party sent before the judge took the seat are not visible to the judge. After a key change, messages sent to the previous key still arrive in the same case, as long as that key is on this machine. Messages are signed; the recipient's relays are looked up at public directory servers, and the message travels through those relays; a file is encrypted and put on a file server, and a fetched file is kept only when it matches the hash in the message, then a receipt goes back to the sender; one that does not match is named and not kept.

On the line for everyone a party can send a message hidden from the judge: only the other party gets what it says, and the judge's side (the conversation, the list of conversations, the system notification) has one line, "Sent address information · Hidden from the judge", "Sent a file · Hidden from the judge" or "Sent a message · Hidden from the judge". Which of the three it is, is the sender's word and cannot be checked at that point; when a party later hands in the original as evidence, each message is checked (see "Evidence store").

Turn on "Receive case messages" in Settings › Messages and notifications (the first time sets them up and publishes this seat's messaging address and its relays and file servers), or press "Set up" on the Messages tab. Adding or removing a relay or file server only saves the list; it never sets messages up for you. When no relay takes what is published, the app says that it was not sent and why for each relay; the setting is kept, and while the app is open it is sent again every minute until one takes it. Where only some did not take it, they are named. A message that did not reach someone says in its own line whether the directory server, the relay or the file server was down, and can be sent again with "Resend". The bell on the card mutes the case; "More" closes receiving for the case (messages sent meanwhile are not kept, and the other members can see it). While the desktop is locked nothing is received; it catches up on unlock. New messages show at the top of the Notifications page under Messages, one row per conversation that opens the case's Messages tab, and as system notifications, muted cases aside.

Command line: `judge-message-lines`, `judge-message-list`, `judge-message-inbox`, `judge-message-status`, `judge-message-read`, `judge-message-send`, `judge-message-send-file`, `judge-message-resend`, `judge-message-fetch`, `judge-message-mute`, `judge-message-receiving`, `judge-settings-messages`, `judge-settings-inbox-add`, `judge-settings-inbox-remove`, `judge-settings-files-add`, `judge-settings-files-remove`; `--case` and `--contract` name the case, `--line all` or a party's address the line. Without the desktop the three reading verbs first pull once from the relays and keep what arrives on this machine, so with the desktop open they answer `E_HOME_HELD`; read through the desktop with `--home` instead.

### Evidence store

For each evidence letter a party sends on its private line, this seat checks three things in the round that receives it: every ciphertext is fetched and matches its hash; the manifest opened with this seat's receiving key has the hash the letter names; the chain holds that manifest from that party. Only when all three hold does the pack land in the case file and a receipt go back to the sender; when one fails the evidence card in the conversation names it ("Files do not match", "Manifest does not match", "Not found on chain"), and nothing lands and no receipt goes. While a relay, file server or node does not answer, or the desktop is locked, the card says "Cannot be checked yet" and the next round checks again.

The Evidence tab groups items by who submitted them: Party, Verifier, This seat. Each item has a number (such as Buyer-1, Verifier-1, Judge-1), counted within its class in the order the items were submitted on chain, so a later pack never changes an earlier number; a verifier's number follows the order this seat added them. An item on chain that never reached this machine says "Not received"; while this case's members on chain are not read yet its letter may be here and not open, so it says "Can't be read right now" and changes by itself once they are read; one whose letter is here but not checked yet says "Checking evidence", and one that failed its check says what did not match; one in the case file but still sealed says "Not open": open it on its details page before saving it. What the submitter wrote with it shows under the item and in its details; one this seat added and that is not yet on chain says "Waiting to land"; one whose commit was refused shows the refusal, with "Retry" to commit it again and "Remove" to take it out of the store and the case file. An item's save key saves it, with its manifest, into a folder named by its number in the folder chosen; if any target is already there the whole item is refused and nothing is written. "Save all…" saves each checked item. "Add" in the Verifier and This seat groups: adding a verifier's evidence picks the verifier and the pack folder and points to the commit the verifier made, with no second commit; adding this seat's evidence picks files (one per press of "Choose a file") and commits the manifest hash on chain; either tells everyone in the group.

When writing a verdict, "Insert citation" on the Evidence tab and "Cite evidence" in the text's tool row put the citation at the cursor, shown as "〔Evidence Buyer-1〕"; the text keeps a link that carries the manifest hash, so a citation whose words are changed still names the same item, and before signing out each citation is written again under the store's number, and the confirmation shows the text as it then stands. The sign-out check "All cited evidence received" asks that every cited item is in the store and checked.

Where the evidence handed in holds a message record, the item's details page has a "Messages" part: each message with who, when and what it says, and what was checked: whether the signature is valid and is a member's of this case; whether it matches a hidden message this machine received, and when, or the message itself had already been received. One that is neither says "Not received before": who signed it is certain, when it was sent is not. That does not mean it is forged: messages may not have been set up yet, or this machine is a new one. For a file it also says whether the file is in this evidence. When this machine's own record of the messages does not read, it says "Cannot be checked yet". A record that was changed says "Message record failed verification". One that lacks the binding of a sending key says "The binding of a sending key is missing; cannot be checked": that does not mean it was changed; ask the party to hand it in again. Neither lists its messages.

Command line: `judge-evidence-list`, `judge-evidence-save`, `judge-evidence-add` (`--manifest` retries one item), `judge-evidence-drop`, with `--case` and `--contract` naming the case; the checks show in the `evidence` of each evidence letter in `judge-message-list`; the checks of each message in a record are in `letters`, `unverified` and `unverifiedWhy` of each item in `judge-evidence-list`, without the words.

### Verdicts

"Awaiting ruling" lists each disputed case that waits for your ruling ("Case", "Submissions"); a case nobody disputes is on the "Cases" page under "In progress", and a final one is not listed. Below it the submissions are listed ("Class", "Submitter", "Anchored at", "Check status"), searchable by case, submitter or class. Open a case to write the ruling; the ruling text is written with the text editor (see "Text" under "Covenant"). Of the checks before signing out, only some hold the sign-out back; the others that are not met only warn ("These items are not met; they only warn, and the sign-out goes on", then what each one lacks). The sign-out card first reads the chosen rung's split; its key lights once that has read, or failed to read. It shows the text to be published and its length, exactly as it stands and read-only; scroll a long one to its end. What is shown is what is signed out, and once public on chain it cannot be taken back. One that did not go out says "The ruling was not sent" and why.

**Governing documents and the case file reader.** Each seat keeps a terms digest on chain (the SHA-256 of the terms document's whole bytes; for a claim seat, of its class document). Once an evidence pack lands in the case file, this seat matches each seat's digest against every file landed for that case at that venue: a file whose SHA-256 equals it is that seat's governing document; each new pack is matched again. The verdict page's "Evidence" has a "Governing documents" group with a row per seat (seat, terms digest, the matching file with "Match", or "Not received"); the pack's file table shows each file's SHA-256 and marks a match "Governing document · seat n"; a case awaiting your acceptance lists the group too; the checkout item "This seat's governing document is received and matches" only advises. The terms text comes two ways: the parties put the terms document in an evidence pack, and it is recognised once landed; or you hold a copy (a terms file a venue exported, say): pick it under "Check a file" on the case page, and this seat hashes it against the case's seats, names the seat it matches and shows it read-only, or says in that row that it matches none, with the file's digest below; leave the case while choosing the file and the result is there when you come back. "Read case file" on the case page opens the reader: every landed pack and file of the case; a file opens only once its SHA-256 and length match its manifest, else it is refused by name and not shown; Markdown and plain text show read-only; any other file has a "Save to…" row: pick a folder and this app writes the checked original there (refused, not overwritten, when a file of that name is already there), after which the row turns to "Show in folder" for the saved copy; this app never opens or runs it for you. Every file received from someone else is saved marked as coming from outside, so the system asks before it is first opened; one that cannot be marked is not saved. On the command line `cases` gives each seat `governing` (`received` says whether it has arrived), `open-sealed` answers its rows whether or not every file opened, and each file item of `case-pack` and `open-sealed` carries `sha256`, with `governingSeat` on a match.

**"Sealed evidence"**: shown when the evidence pack holds ciphertexts (a party's `sealed/` folder sealed to this seat, or the `.age` files of a verifier's pack), judged once as the pack is taken in. "Open with this seat's receiving identity" opens it, lands it under its manifest names in the case file and checks each file against the manifest ("Delivered", "Not delivered"); another `.age` file can be chosen, and none uses the one the pack carried.

### Ledger

The toolbar has "All" | "Pending" (the pending queue, with its count) | "Ledger check" | "Precedent search" and "More".

- **"Ledger status"**: the last ledger check and the root's state, for example "Never checked: no network set yet" or "Root not confirmed on chain". It folds open to the full check. When nothing is missing but a node did not answer, it says "Not fully read" and which nodes; "Ledger check result" on the Notifications page is yellow too, and opens Settings › Network. Wait for the node, or change it, and check again. Where only one node is configured the result is as usual, followed by "Only one node is configured; no second node checked it".
- **"Put all on chain"**: sends every pending entry in one transaction per chain, after a confirmation card that shows the cost.
- Search by number, type or summary ("Find by number, type or summary"), with "Start date" and "End date".
- Each row is one entry: its number, its type ("Create the ledger" for the root), its summary and its anchor state.
- **Judgment proof kits** (under "Ledger check", the judge seat): when a ruling goes on chain through its venue the desktop keeps its proof kit, by which the ledger still shows it on chain when offline or once the node no longer gives old receipts. Judgments whose kit was not kept then show here as "N judgments have no proof kit yet"; "Take them now" takes them from the transactions that carried them (the command line's `kits-keep` does the same), and opening a judgment that has none yet takes it once by itself; the row is gone when none is owed.

### Covenant

The covenant is edited as a draft ("Save draft") and published as an `amanah` entry. "Preview full text" shows it as it will read. The tabs:

| Tab | What it holds |
|---|---|
| "Acceptance" | Whether and how new cases are taken; "0 means no new cases". With "Automatic (Desk)", cases are accepted while the desk is open and unlocked, whichever page is shown; only a case whose fixed quote is the one you published is accepted by itself. Where the quote could not be checked it is not, the case page says why, and you can still accept it by hand. Where the fee or a period was changed it cannot be accepted at all, since you could not rule on it; one already accepted can only be left with "Leave case". The limit counts cases: the seats of one contract take one place together |
| "Venue" | "Declared venues" ("Type", "Quotes"), one row a venue with the chains it is on; what is quoted alike is one quote, with every token and chain listed in it, and only where one cell differs, such as a rate or a window, or one token is charged another amount on another chain, are there more, the full covenant saying what differs; "Add venue" (one row per chain for each preset venue, each with "Add") and "Add a custom venue" ("Type": address item or standard item; with two or more chains, a "chain" cell as well); a venue's "Chains" says "Declared here" or "The covenant on this chain does not have this venue yet" per chain, the latter with "Add to …"; "Remove venue" takes the venue out with its quotes, the confirmation card listing the quotes removed |
| "Fees" | The quotes per venue; the ruling and offer windows are typed in "Days", "Hours" and "Minutes"; "Settlement price source (contract address)" takes a contract address only; a venue whose fees are the same on several chains has one table, changed on all of them at once, and one table per chain where they differ; "Same fees for all venues" applies one quote to all, and turning it off brings back what stood before; "Resignation terms", one of three ("Full refund", "Amount to the seller", "Split the amount"), shown the same in the preview, the judge's detail and the case card |
| "Text" | The text of the covenant, in the text editor |
| "Publish" | The four steps of "Publish version N" (create the version, anchor, build the judge document, publish the judge document), a step that has not reached a chain marked yellow with that chain named, and "Send missing" below it sending the same version there, no new version made; the card's three cells (name, home page, remark) and the "Current card"; after a key change, or when the card changed, "Publish the judge document again" sends it once more from the current key, the covenant version unchanged; a sheet first names the chains, the number of sends and the fee. When the judge document has fallen behind, the notice at the top of the Covenant page carries the same key. When the quotes in the published covenant do not follow "Acceptance", the top of the Covenant page and the "Notifications" page say so; publish another version here |

**When a venue moves to a new contract**: ERAVON has a new contract, and "Add venue" lists the new one alone, "ERAVON - Escrow". A covenant that already declares the earlier one goes on with it: it is named "ERAVON - Escrow (earlier contract)", and its quotes are changed and published as before. To take cases on the new contract, add it as well, give it its quotes under "Fees", and publish another version under "Publish"; both can stand in one version, each with its own quotes, and a case goes by the quotes of the contract it is on. Do not remove the earlier venue while cases on it are still open: "Remove venue" takes its quotes out with it. If you removed it by mistake, "Add venue" has a row for it until you publish a new version: press "Add" and write its quotes again.

**The text editor** (also used for rulings; where a case has several seats, each keeps its own draft): it keeps Markdown and shows it formatted; the tool row is "Heading", "Bold", "Italic", "List", "Numbered", "Quote" and "Code", and pressing a tool again takes the format off. "Import text" replaces the whole text with a UTF-8 file you choose; a file that is not UTF-8 is refused by name and the text stays. Under the editor, the character count; the SHA-256 of the text is under "Show details". "Clause templates" keeps clauses by category ("Save as template", "Template name"); the category can be one already there or a new one typed in.

### Guild (Judge)

- "Guild": "My guilds" lists the guilds whose roster lists you ("Guild", "Guild track version"); "Join guild" asks to join one, "Refresh" reads again. A judge with no covenant of their own gets a judge file on joining, naming this guild's covenant copy and published on every chain of the home; that judge file is not an offer of their own, and a seat naming them is not taken, which the case's offers section says; the covenant page shows a note that the judge file names the guild's covenant copy. When the judge file is not sent, or is owed on some chain, the message names the chains and where to send it (on a home with several chains, "Send missing" in the network page's "Cross-chain alignment check"; on one chain, "Publish the judge document again" under Covenant › Publish). A guild opened reads its current covenant by its pointer: a track behind it offers "Follow the new version" (past its confirmation card, one transaction from this seat's key), a roster that no longer lists this seat offers none; "Read the guild again" reads once more. When a case's venue is listed by the guild's current covenant and this seat still holds the old copy, accepting the case shows "The guild covenant was updated"; press "Update the copy", then accept again. Its "Covenant" tab has two folds, "Guild card" and "Covenant text"; its "Fees" tab lists that version's quotes for each venue.
- "Income": "Guild income" per case ("Settled", "In progress", "Standby fee credited", "Ruling fee credited").

### Tools (Judge)

- **"Verifier"**: the verifiers you invited ("Invited on", "Last read", "Status"); "Invite a verifier" makes an invitation, "Write the bench" writes the list of verifiers you work with; below, how many verifiers list this seat. "Check a returned report" takes a report or a withdrawal report and names each item: "Paper check", "Dispatch note", "Pairing" (the verifier's current key read off the chain).
- **"Dossier archive"**: dossiers kept per case, with "Due for destruction", the "Retention rule", "Copies", "Backup" and the "Destruction records".
- **"Broker"**: broker declarations. "New declaration" takes the "Broker address" and "Term", then a "Payout method": with "Public split" the chain's public split contract divides each payment among the parties at once; with "Own contract" you give your own "Payout contract", and GALEED does not check how it divides; a wallet, which is no contract, cannot be published. On a chain without the public split contract that choice is greyed and the form falls to your own contract. "Share per case" is typed segment by segment, days and share, up to eight with "Add a segment"; "Last segment has no end" leaves the last one open. An own contract takes one segment. "Notes" are optional. "Publish declaration" first reads the document back with this desktop's own reading and sends nothing that does not read; a covenant that names no venue on this chain stops it, and the covenant is to be completed first. The confirmation sheet says segment by segment what the broker and the case judge get, the "Covenant relied on" and the estimated fee; its key lights once "I have checked the above" is on. A declaration cannot be withdrawn or changed once published.
  "Published declarations" lists one a row; one opened shows its ID, transaction, segments and clients. After "Replace declaration" the page reads "Needs consent" with the network, the registry address and the old and new declaration IDs, each to copy, to hand to the broker the old one names; the replacement stands once that broker sends a consent from the address the old declaration names, and until then the old one stays in force. The same page estimates, as of now, whether each client stays covered; it is decided when the consent is on chain.
  "Add client" is open while the declaration is in force and in its term; "Extend share to" may be left empty and only ever lengthens. When the client already has an earlier note, the sheet says which one and whose, and it can still be sent. "Clients" gives each one's current segment, end date and state; one opened shows the note's transaction hash on each chain (to copy), its block and time, and "Not on chain yet" where it is not there; "Covered cases" gives the segment each case took, its fees and the broker's share. The check at the top takes the publisher and the case address and answers "Registered as declared", "Not registered yet", "Breach", "Undetermined", "Out of scope" or "No verdict", with the registry, the succession book and the block it read; when a reading fails it gives no verdict and names what could not be read.
- **"Address book"**: the addresses this seat has named ("Saved name", "Address"), with "Search by name or address" above; "Add address" on the toolbar takes a name and an address, refuses an address that already has a saved name, naming it, and holds a mixed-case address to its checksum. A row opens "Edit label": "Save", "Change address" (the new address under the same name, the old one deleted) and "Delete". In the details of a case, a member, a complaint, a verdict package, a referral and a task, the party row shows the short address and the saved name (the short address copies on a click), and opens a sheet to name the address or clear its name; a named address in a table shows its name. Venue names and case notes stay as they are and are not listed in the book; a venue this seat subscribes to cannot be added to the book, and its name is changed under Subscribed venues on the Case page.

### Wallet

- **"Withdraw"**: "Remuneration" seat by seat ("Withdrawable", "Payout"), with "Withdraw all"; a network that did not read this time is named above the list, and the total reads "without" it; where an earlier identical withdrawal had no receipt and has landed since, pressing again only says "The earlier transfer has landed; nothing was sent this time", and one more press withdraws again; a second accepted seat at one venue is counted in the row above, and a seat not accepted yet reads "Offers". A seat a broker declaration or your guild's dues declaration covers carries "Declared" in its "Payout" cell: "Registered", "Registering" or "Not registered", with the reason under the row when the automatic registration did not go; a row that cannot be judged shows "Not determined" with why, and cannot be withdrawn. Money registered to an address the public split contract opened is listed apart under "Split contract", one row an address, with the cases it serves, "Paid out", "Could not be paid" and "To settle"; a row with a balance has "Settle". After a withdrawal lands in a split contract the desktop settles it once; with too little left for the network fee it waits, and "Settle" does it later. A share its receiver cannot take in this token stays in the contract as "Could not be paid"; press "Settle" again once the receiver can.
- **"Payout address"**: one card of three rows. The "Payout wallet" per venue and settlement token, registered with the first withdrawal; "Withdrawal reminder"; "Register declared cases automatically", on from the factory: once a covered seat is accepted, the desktop registers the declared payout after its background duty reads the wallet, opening the split contract first when the declaration uses the public split and its address is not open yet. Turned off, the first withdrawal registers it as before, and a covered row not registered has "Register early", which only registers the declared payout.

Every withdrawal and registration goes through a confirmation card that says where the money goes and what it costs. A covered seat has one destination only, the declared one: the card gives the declaration and its segment, the split contract's address and each party's part, then the steps "Open contract", "Register, withdraw" and "Settle" with the network fee of each; settling asks for a higher balance, and the unused part is not spent. A registration is made once and cannot be changed. The "Withdraw all" card says each row's destination, and a row that cannot be judged reads "Skipped" with why; once it is sent, "Withdraw all results" below lists each row as "Skipped" or "Withdrawal failed" with why, or "Sent" with its transaction hash, and is cleared at the next wallet read. An opened row gives the payout address, the declaration and the segment applied; when it is registered to a split contract, also that contract's address, the cases it serves, what is to settle, and each payee's share, paid and unpaid amounts. When an old key still holds a balance after a seat was handed over, "Old keys' balances" is listed at the top, one row for each network, to "Send ETH" or "Leave it"; the confirmation sheet gives the amount sent and the most the fee can be. If the old key receives more after either, it is listed again.

---

## 8 · Guild

#### Home (Guild)

- "Silence warnings" and the "Guild overview": "Seat", "Ledger check", "Lapsed seats", "Rulings due soon", "Open successions", "Complaints open / closed", "Subscribed verifiers · active". These are read from the chain fast (only the entries their judgment needs); "Ledger check" is the members' audit results, audited in the background when you press "Audit" (and at each duty refresh, where the guild's "Automatic audit" is on).
- The tiles "Judge" and "Venue" ("View terms").
- The judges on the roster, and "Recent publications".

### Guild (the guild's own page)

| Tab | What it holds |
|---|---|
| "Roster" | The judges on the roster ("Saved name", "Address", "Status", "Since", "Ledger", and their succession and code state: "Succeeded", "Awaiting take-up", "Has code"), "Add judge", "Read ledger from chain" (each member's ledger read off the chain the way every reader reads it), the "Guild card" ("Name", "Home page", "Remark" and when it was published, read from the registry contract; "Edit card" opens its page, where "Publish card" sends it on its own and the roster stays), "Look up a guild card by address" (a guild address, an address from before a key change too, or a guild pointer; "Read card from the registry"), the verifiers who accepted this guild's subscription, the accepted procedures and the "Key changes"; a judge opened shows the "Current card" (read from the registry contract) |
| "Publish" | "Check before publishing", "Kind of change" ("View changes"), then "Publish roster"; changes not viewed only warn; "View changes" lists who is removed, with the complaint and the reason; a roster the same as the one on chain is not sent ("Same as the current roster"; the command line's `roster-publish` refuses it too) |
| "Roster history" | "Read history", "What readers read now"; the version in force on chain can "Overwrite the draft with this version"; the versions published ("Version", "Anchored at", "Issued", "Judge count"); comparing two versions lists who was removed, with the complaint and the reason the removal gives |
| "Panels" | "Judges available": each member's place on the panel is the engagement's own judgment, whether the chain has the entry with which they put a copy of the guild's current covenant on chain (their whole ledger is not read), those left off said with why ("Same final address as an earlier row; one seat", "No anchored copy of the guild's current covenant in its ledger"), "Read members' ledgers again" reading anew; the engagement's confirmation card lists the members on the panel and those left off; "Engage a panel" for an "Address item" or a "Standard item" ("Venue contract", "Venue code hash", "Valid until (optional)"; the "Covenant word (sha256 of the guild's current covenant text)" is read from the chain, not typed), then "Engage"; a guild with no covenant published does not engage; the date is a year on unless you change it, can be typed, and cannot be earlier than the end of the one in force; with several networks each is sent in turn, the bottom-left corner naming the one it is on and whether it is reading or sending, one that takes too long to read is stopped, saying where it stopped and that nothing was sent, nothing is sent either on one where a member's copy of the covenant could not be read, a network that already has the same engagement is not sent again, one that did not take it is named with the reason, and "Engage again" sends only those; once engaged, a new covenant version, a changed roster, a member's new key, and the last 30 days (past the half of one shorter than 60 days) or the end of its date are named there with the network, and in "Notifications", until you press "Engage again"; "Deploy router" puts up a standard router from the guild's key ("Rule table" optional, none being "Any member, drawn uniformly"), on chain past its confirmation card, its address filled into "Router"; the "Engagements" |
| "Guild status" | "Guild pointer", "Use counts", "Standing" ("Current state", "Read history"), and "Change guild address" ("New address", "Change"; after the change, the roster, card and covenant are published again from the new address, and the notice at the top names whichever is still to go) |

The roster is edited as a draft ("Save draft") and published only after the check before publishing passes ("The check before publishing has not passed" until then).

### Ledger (Guild)

The same page as the judge's Ledger (section 7): the toolbar has All | Pending (with its count) | Ledger check | Precedent search and More. Transactions the command line hands over through the desktop wait under Pending for you to send or delete.

### Covenant (Guild)

The guild's covenant, in the same tabs as the judge's. Under "Acceptance", the row "After draw" sets how a drawn judge takes a case, "Accept on draw" or "Offer first", for every venue at once; each venue's present setting is listed below it, and neither side is selected while they differ. The covenant goes to the registry contract as a document of its own (`galeed.guildamanah/1`): the "Publish" tab compares this draft with "The covenant the registry carries" ("This draft is the current covenant", or how it differs), and "Publish covenant" opens a confirmation card that says "The whole covenant (text, venues, quotes) goes on chain with this send, readable by anyone". Joining members and panel engagements read that one on chain.

The two generations of the ERAVON contract are two venues: each has its own quotes in the covenant and is engaged once under "Panels". A guild engaged on the earlier one presses "Engage" for the new one as well; until then nobody trading on the new contract can choose the guild. The two engagements each have their own members and expiry, and the earlier one stays until the cases on it are done. "Engage a venue" does not list the earlier one for a guild whose published covenant has no quotes for it.

### Review

- **"Member record"**: one row per judge on the roster ("Ledger", "Overdue rulings", "Days without a record", "Resigned in dispute", "Lapsed", "Case count"). "Ledger" and "Days without a record" are the background audit's result (not audited, auditing, the result, the audit stopped unexpectedly); the other columns are read fast. "Overdue rulings" and "Lapsed" leave out cases on a quote the member did not publish; the member's page and the "Guild overview" say how many. A case whose quote could not be checked is counted as before, and the page says how many. "Audit" after the candidate's address queues everyone's audit in the background; once every member has a result it reads "Audit again". A member's page opens its "Archive" with "Ledger audit": how far it audited and when, and how many entries since are not audited. The "Figures" page counts audited members' cases only, and says how many have no result yet.
- **"Admission"**: an applicant's address; first "Quick check" (addresses looked up, the ledger read fast), giving the "Quick conclusion" (current address, earlier addresses, unclaimed succession claims, address code check, lineage and registry, ledger audit); "Audit" on the "Ledger audit" row queues the background audit, and "Generate report" is available once the audit has a result. "Lapsed / seats" in the report is counted as in the member record: a case on a quote the applicant did not publish is left out and said, one whose quote could not be checked is counted and said.
- **"Complaints"**: "Record a complaint" takes only a party's signed complaint file (`eravon.complaint/1` or `miknah.complaint/1`, each as its own app writes it): picking the "Complaint file" previews the complainant and its role, the judge, the case, the complaint and each attachment, and "Take in" checks the signature, the seat and the party against the chain (the party by its key now on the succession book), running the six checks at once where a dispatch note is attached; the same file again says "This complaint was received before"; and the complaints recorded; anchoring a disposition opens a confirmation card that says "The whole document goes on chain with this send, readable by anyone".
- **"Key changes"**: listed addresses whose key changed ("Listed address", "Resolves to", "Pending key"); "Read".

### Tools (Guild)

- **"Verifier"**: as for the judge, plus the "Verifier ledger" ("In progress", "On time", "Open claims"), "Import dispatch note", "Import report", "Record claim" and "Close claim".
- **"Seat report"**: "Guild statement", "Compose"; sending opens the same whole-document confirmation card, and a report changed after it was saved is not sent.
- **"Broker"**: as for the judge; the declarations and client notes are documents the guild publishes to the registry from its own address. With the public split the guild may keep a "Guild share" of its own, paid to the "Guild payout address"; one contract then divides among the broker, the guild and the case judge. A declaration covers cases seated under the guild's covenant; members must update to this version first, or their first withdrawal registers their own wallets. "Covered cases" lists every member's cases with one more column, "Judge".
- **"Dues"**: "Current declaration" gives the current one's ID, "Payout method", payout address, "Dues share" and "Period"; after "Stop", cases seated no longer owe dues, and cases already seated are not affected. "New declaration" takes a "Payout method", the "Guild payout address" or your own "Payout contract", the "Dues share" and the "Period"; guild cases seated in the period that no broker declaration covers register their payout by it, and a later declaration follows the one before. "Members' registration" lists each seat: "Verdict", "Judge", "Case", "Seated at", "Case fees" and "Dues owed" (in a narrow window "Case fees" is inside the row; click a row to open it); one registered elsewhere reads "Not as declared".
- **"Address book"**: as for the judge: the addresses this seat has named ("Saved name", "Address"), with "Search by name or address" above; "Add address" on the toolbar takes a name and an address, refuses an address that already has a saved name, naming it, and holds a mixed-case address to its checksum. A row opens "Edit label": "Save", "Change address" (the new address under the same name, the old one deleted) and "Delete". In the details of a case, a member, a complaint, a verdict package, a referral and a task, the party row shows the short address and the saved name (the short address copies on a click), and opens a sheet to name the address or clear its name; a named address in a table shows its name. Venue names and case notes stay as they are and are not listed in the book; a venue this seat subscribes to cannot be added to the book, and its name is changed under Subscribed venues on the Case page.

For a guild in company mode, these two tabs show one line in place of the form, and nothing can be published.

---

## 9 · Verifier

#### Home (Verifier)

- "Drop a report file": drop the report file (or click to choose one); "Reports" > "Write report" opens with it.
- "Reports to submit", "Open tasks" ("View tasks"), "Exit pass" ("View passes"), "Subscribers" ("View subscriptions").
- The tasks ("Judge", "Case", "Deadline", "Relation", "Status").

### Tasks

- **"Inbox"**: the tasks dispatched to you, searchable by judge, case or task ("Anchored at", "Deadline", "Relation", "Status"). "Import dispatch note" takes a dispatch note a judge handed you; a note that does not read is said with why. "Judge's ledger" takes the audit input a judge handed you, or the judge's archive (its folder, its ledger room or its manifest), which is audited on the spot as the command line's `audit` does. A task given up has "Export for the judge" on its page: the withdrawal with its note in one file, which the judge checks on the command line with `papers-report-check` and `papers-pair`.
- **"Refusal record"**: "New refusal record": choose its dispatch ("Choose dispatch"), fill in "Place and events", the "Platform order number" (optional), the "Photo digests" and "Turned away at" (optional; none is now), then "Sign record". The "Signed records" are listed below; "Export for the judge (note, pass and record together)" exports the three papers together, and the judge's door checks at the record's moment. "Check a refusal record" takes a record and names each item: "Paper check", "Dispatch note", "Pass", "Pairing".

### Ledger (Verifier)

The same page as the judge's Ledger (section 7): the toolbar has All | Pending (with its count) | Ledger check | Precedent search and More. Transactions the command line hands over through the desktop wait under Pending for you to send or delete.

### Exit pass

The dispatches that wait for a pass ("Judge", "Case", "Procedure", "Anchored at", "Deadline"), searchable by judge, case or procedure; the passes issued ("Order number", "Valid until", "People"), found by the same search box. A pass is issued as a PDF with its code; anyone can check it with "Check a pass".

### Reports

- **"Write report"**: "Choose task", write the report, then "Sign report". Each evidence file is sealed to the judge's receiving key: one current receiving key picked from the judge's ledger is used; with several candidates you pick one, and the confirmation card names it; with no receiving binding in the judge's ledger, or with a receiving key not of the current evidence law's form, failing the modulus check or holding a small-order point, the report is not signed and the gate names why.
- Once a report is signed, a commitment of it by this seat on chain shows as "Report on chain" with its block, and "Submit" is not offered again.
- **"My procedures"**: the procedures you follow ("Name", "Applies to", "Status": "Being used" or "Unused"); "New procedure": the text in the text editor and the "Required items (one per line)", then "Save", which opens that version's page (with its hash).

### Subscriptions

- "Served": the guilds you serve; "Confirm on chain" reads the list from the chain.
- After a key change, while the current key has no list yet and an earlier key had one, the page starts with "Migrated, awaiting the new key's list (n)": when the current key is on this device, press "Publish the list under the new key"; when it is not, the page says on which device to publish it.
- "Invitations": invitations waiting; "Receive invitation" takes an invitation file. Accepting one from an inviter that has not published its roster or judge document on the registry yet says so at the page's head; accept once it has.
- "Citations": where you are cited ("Case", "Anchored at", "Judge").

### Address book

As the judge's "Address book" under "Tools", in the sidebar below "Subscriptions".

### Check a pass

"Check a pass" is on the passcode gate (under "Forgot passcode") and on the wizard's first step: it needs no identity, no key store and no passcode, and reads no data folder. Dropping a pass PDF or image onto the unlocked window opens it too, with that file read.

1. **"Pass"**: "Paste" the text starting with `galeed-pass:`, or "Pass file": drop a pass PDF or image, or click to choose one.
2. **"Judge"**: the judge's "Address" (`0x…`), typed in or read from a "Contract file" (one address in the contract fills it in and is marked "Source: contract"; several are offered to choose from). The judge is never taken from the pass.
3. **"Network"**: the chain the pass's case names (before a pass is taken, "The chain the pass's case names", no chain set first), and the nodes, registry address and starting block it is read with, shown and not typed. Two switches: "Check the verifier is on the bench" and "Use device time if the chain is unreadable".
4. "Verify" (the keys sit on one row at the right, with "Return" before it).

The "Verification result" lists the checks one by one, each passed, failed or not found (grey means "not found", not "failed"), then the verdict; a partial verdict has its own colour, never green. A check takes every log of the judge's ledger, checks its structure on this machine and proves only the few that decide the answer, saying "Checking the structure" meanwhile; when more must be proved, the dispatch line first says "This one counts". Where the ledger holds no dispatch of this note and the entries left untested could change the answer, nothing is judged: the line reads "Dispatch on chain · Cannot decide", in grey, and no whole audit starts by itself. "Offline: on-chain checks not made" says that no node answered. Where the judge's ledger was read on one node only while others are listed, the first check judges nothing and says "Only one node vouched for this read; check again to go ahead"; pressing "Verify" again for the same pass checks it on that node's word. On the command line, `papers-door` does the same, keeping the telling in the `--data` folder (without `--data` it refuses every time).

---

## 10 · Notifications

"Notifications" in the sidebar lists what needs your attention for the current seat, and pressing a row opens the page that deals with it, for example a pending entry, a whole-machine backup not made yet, or a ledger never checked. The number next to "Notifications" counts the amber and red rows.

When a batch sent from this machine has its receipts but the self-audit has not counted those entries yet (the node read is behind the chain), the Notifications page shows a row and the self-audit is read again every 15 seconds; still not counted after ten minutes, that reading again stops and the row says "no longer read again every 15 s, the periodic self-audit still reads". A check by hand or the periodic self-audit reads the chain as usual, and the row goes once they are counted.

---

## 11 · This desk's own settings

The settings list carries this desk's own sections after the family's "Local data" and before "Command line and AI control" (section 11 of the manual), for the seats that have them:

| Section | Seats | Contains |
|---|---|---|
| "Tokens" | judge, guild | The tokens listed on this machine ("Built-in" ones and the ones added with "Add a token"), in one section per chain, each ending with "Add a token"; a token opens its detail: "Used in" lists the quotes on that chain that use it, "Read on chain" the name and decimals read on chain, with "Remove…", "Change decimals" (only for decimals typed by hand) and "Close" |
| "ZIKARON" | judge, verifier | The ZIKARON machine folder this desk reads kits from ("ZIKARON folder", optional) |

Three of the family's sections carry rows of this desk's own as well:

- "Identity key": "Rotate signing key" and "Sign this address into a Zikaron identity" rows (the latter takes a ZIKARON identity's address and signs a consent with this seat's key; once signed, it can't be withdrawn; on the command line, `face-consent`); for the judge, a "Case intake" section (the registry's "Taking cases" or "Not taking cases", one key "Pause" or "Resume", its confirmation card saying the effect) and a "Payout wallet" row ("Edit" opens a dialog to change the payout address).
- "Network": a "Public split" section, one row per network: "Deployed", "Not deployed yet", "Other code" or "Could not be read".
- "Local data": in "Backup and restore", the judge and the verifier have three more rows, "Export archive", "Restore from archive" and "Import an old ledger" (see "Backup and restore" in section 11 of the manual); under the family's rows, "Fetch ledger" while the ledger is behind the chain, or while an identity restored here has not fetched its ledger yet (from a folder or a whole-machine backup file), and the old data set aside when there is some. Two more rows hand the ledger over and take one: "Hand over the ledger" writes this seat's whole ledger as a handoff file into a new file in the chosen folder (pressed again while handed, the same handoff again), after which writing here greys out and says why; "Take over a ledger" takes a handoff file or an archive's folder, landing it where the paper itself says (a handoff's genesis signer, an archive's identity; on a successor's machine, the household whose record names a key of this vault), someone else's ledger refused by name; this machine writes it after. The command line does the same with `hand-over` and `take-over` (see "Handing a ledger over" in section 12 of the manual). For the guild, "Local data" also has "Automatic audit" (off by default; its subtitle starts with "Current state:" and says the state: off, nothing reads a member's ledger whole by itself, only "Audit" does; on, the duty refresh does too) and "Proof kits folder": the folder of the kits the judges handed over, whose anchors are then taken from their kits, asked of no node, whenever a member's ledger is read ("Choose folder", "Clear").
