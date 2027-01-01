# Changelog

[中文](CHANGELOG.md) | English

## 0.1.6.1

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.6.

This version mainly mends case messages and the reading of cases: a message that was not delivered says which kind of server was down, cases not read in full say "Not fully read", and nodes that did not answer are named. Besides that, when an earlier transfer has landed since, the app says that nothing was sent this time; the transactions counted before a key change or an engagement are reckoned more closely; and a guild no longer engages while a member has not been read.

### Upgrading from 0.1.6

- Install over the old version; local data is used as it is, and nothing has to be done by hand. With "Receive preview releases" on, checking for updates in 0.1.6 offers this version. If you come from an earlier version, read the upgrade notes of the versions below as well.
- **Guilds that engaged in 0.1.6 should check that no member was left out.** A member whose copy of the covenant could not be read used to be left out while the engagement went out. After upgrading, look for a notice under "Panels" and press "Engage again".
- Published covenants need not be published again.
- Going back to 0.1.6, the data still opens, and nothing has to be done first. Do not let both versions write the same data at the same time.

### Case messages

- A message that was not delivered names what was down: the directory server, the recipient's relay or the file server. So does the notice sent to the members when receiving is closed or reopened. A directory server that was down used to be reported as the relay.
- When case messages are turned on or off, or a relay or file server is added or removed, and no relay takes the change, it is sent again every minute while the app is open, until one takes it. You used to have to do it again yourself.
- Once messages fill the view, the one you just sent scrolls into sight.
- The messages of a case fill what the window has left and scroll inside; the page no longer grows as it is scrolled.

### Cases, the ledger and nodes

- When the cases were not fully read, Home, Verdicts, Cases and Wallet say "Not fully read" instead of 0 or none. Numbers read in full once are marked too when a network is lost later, and a guild's Home says so for a member that was not read instead of 0.
- A judge's income by guild says "Not fully read" when the cases were read only in part, also when a network is lost after they were read in full, and is counted again once they are.
- When only one node answered for the cases and the answer was not taken, Notifications says what was not read and what to do next, no longer "Last send failed" or "Nothing needs your attention". Whenever the sidebar says "Sync failed", Notifications gives the reason.
- When a node does not answer and the ledger is not fully read, Notifications and the ledger page turn yellow and say which nodes; they used to say "Complete". Where only one node is configured, the result is followed by "Only one node is configured; no second node checked it".
- When a ledger check did not finish, its result says "Not audited this round" instead of "Intact".
- When a node fails, pages say so in a sentence instead of showing the node's own words, which stay under "Show details". When the log index node is down or behind, the sentence says to check it.

### Wallet, key changes and identities

- Sending ETH: where an earlier transfer of the same amount to the same address had no receipt and has landed since, sending again says "The earlier transfer has landed; nothing was sent this time"; press again to send another. Before, it said "ETH sent".
- Withdrawing from a venue works the same way: when an earlier identical withdrawal has landed since, pressing again only says that it landed, and nothing is sent; press again to withdraw once more.
- The address of a seat on this machine that changed its key is typed once, and "Send ETH" no longer stays grey after an address typed twice is replaced by one typed once.
- Stopping taking cases, resuming and stopping again sends a transaction of its own. When the earlier stop had no receipt and landed later, the app used to answer that the seat had stopped while it still took cases.
- Transactions counted before a key change: a seat that is not taking cases also counts the one that keeps it so. With the confirmation open, a changed balance or statement is priced anew.
- Deleting an identity: one seat handed over no longer lets go of another seat's key that neither the words nor a key file give.

### Guild engagements and covenants

- When a member's copy of the covenant on chain could not be read, nothing is sent on that network and the reason is given. Before, the member was left out, the engagement went out, and the app said it was done.
- A stale engagement whose new covenant or roster has not reached that network says to send it there first, then engage again.
- The confirmation of an engagement says in full how many transactions go out; long network names wrap instead of being cut off. "Pre-engagement check failed" says how many members are ready, 0 included.
- The progress of an engagement at the lower left puts the count before the network's name, "Reading 1/3 · Ethereum Mainnet", so that a long name no longer cuts it off.
- "Send missing" on the covenant and guild pages says it is done once that version arrived, and no longer fails because another version is still missing. The button no longer shows a tick when something is still missing.

### Window

- "In progress" at the lower left lists only what you pressed for and is still running, and lets it go once it is done, failed or cancelled. Taking new messages every minute is no longer shown there.
- The two contract addresses in "Add network" and the password in the backup export are now shown in full.

### Command line and AI access

- `judge-message-lines`, `judge-message-list` and `judge-evidence-list` take the messages of the case asked about alone and no longer wait for every case to be read; the others are taken the next time.
- `to` in `judge-message-send`, `judge-message-send-file` and `judge-message-resend`, and `notice.to` in `judge-message-receiving`: where the directory server was down, `why` is `directoryDown`; it used to be `relayDown`. So is it in the `delivery` of `judge-evidence-add`.
- When a relay or file server is added or removed and no relay takes the change, the same command sends it again; it used to answer `E_MSG_STATION_HAVE` or `E_MSG_STATION_NOT_IN`.
- Where an earlier identical transaction has landed since, `wallet-send` and `venue-withdraw` answer for that one with `earlier` `true`, and nothing is sent; run it again to send another.
- `panel-engage` with a member that could not be read is refused `panel-refused`, `detail` `member-unread`, and nothing is sent; an added network answers `owed` with that `why`, and `excluded` names the member. Running it again reads anew.
- `panel-engage --estimate on` prices every network a run would send on, not only the ledger's root chain; one that already holds the same engagement is not counted, and no longer makes the answer say that nothing is to be paid. Networks that could not be priced are in `unreadOn`.
- `roster-succeed --estimate on` no longer counts the republishing it does not do.
- `vault-init`: when words are imported whose ledger is newer on chain, the prompt names the verb there is, `ledger-retrieve`. It used to say `ledger-fetch`, which does not exist.
- The tool list for AI says that `judge-succeed --reason` takes only `keyrotation` or `handover`.
- The manuals quote the interface as it is now. Three places in `CLI-SCHEMA.md` are put right: five wrong passcodes answer `E_LOCKED`; a ledger is taken back with `ledger-retrieve`; `venue-accept` too refuses a seat fixed on another quote.

### Not verified yet

- The changes of this version were tried on local chains and local message servers, and some of them were looked at in a real window. They have not been tried on a public testnet or on mainnet, nor through the public directory servers, relays and file servers.
- That messages waiting to be checked are still there when a seat that changed its key comes up from 0.1.6 has only passed automated tests; it has not been tried on data in real use.
- What 0.1.6 lists still holds.

### Known limitations

- On a network with only one node configured, cases cannot be read: what one node alone vouches for is not taken. Configure at least two; the preset networks have four each.
- What 0.1.6 lists still holds, except one item that is fixed: in the English window, a long network name no longer cuts off the count in the progress of an engagement.

### To correct in the notes of 0.1.6

- "An identity whose current key has no backup cannot be deleted" left out one case: where a handover from that key is already recorded in its ledger, it can be deleted without a backup.

## 0.1.6

This version can send the ETH held by the current key to another address; reads a venue's quotes as one; lets a guild's engagement make up only the networks that lack it and tells you when it is out of date; and says before a key change how many transactions go out on each network and about what fee. There are also fixes to sending and sending again and to reading cases and evidence, and the app says plainly when a node was not read or something was not sent. It includes every change up to preview 0.1.5.3 and the fixes made after it; everything below is relative to 0.1.5.

### Upgrading from 0.1.5

- Install over the old version; local data is used as it is, and nothing has to be done by hand. "Check for updates" in 0.1.5 and in the previews after it offers this version.
- **Guilds should check whether their engagements have expired.** The default term used to be one day: an engagement made without changing the date expired the next day, and new cases cannot draw from it. After upgrading, look for a notice under "Panels" and press "Engage again".
- **A guild that has used the app should check the acceptance in its current covenant.** When only "After draw" was changed ("Accept on draw" or "Offer first"), the change used not to be saved, with no word of it, and the covenant went out with the earlier setting. If the current version is wrong, correct it and publish again.
- **A judge who has seen "Ruling did not land; anchored through the registry instead" should open that case and check.** The app used to say this when a ruling failed, although the registry held no such ruling. If the case is not ruled yet, send the ruling again before its deadline.
- **After a key change, upgrade first and only then delete the old identity.** Deleting could also remove a key that another identity on this machine still uses, or a current key with no backup. A key already removed comes back only from its recovery words or an exported key file.
- **A case whose fixed quote is not the one you published can no longer be accepted.** 0.1.5 said you could accept it by hand, but once accepted it could not be ruled on, and its deadline then counted as missed. One you have already accepted can only be left.
- The earlier ERAVON contract is no longer listed under "Add venue" and "Engage a venue"; those who already use it go on as before, and cases in progress on it are finished as usual. If you removed it from the draft by mistake, "Add venue" still has its row, and its quotes have to be written again; a guild whose covenant has quotes for it still has its row under "Engage a venue".
- When you leave an ERAVON case before a dispute, the confirmation gives the amounts only if your covenant has the venue's data declarations: change the covenant, press "Save draft" (the declarations of built-in venues are added, and those you wrote stay as they are) and publish a new version, and cases taken after that show them; without them it says "By the venue's own rules". The contract still decides the split, as before.
- A judge who joined a guild earlier sees "Venue data", and the amounts of the item above, on cases the guild drew only after the guild publishes its covenant again and the judge presses "Follow the new version".
- The four preset networks (Ethereum mainnet, Sepolia, OP Mainnet, Base) have four public nodes each. Where you never changed the nodes, the whole set is replaced the first time the data opens; where you did, nothing is touched. The succession books on OP Sepolia and Base Sepolia are now built in, and an address you entered yourself is no longer used.
- An old key's balance that 0.1.5 sent and that hangs because the L1 fee rose cannot be replaced by this version: it gets on chain by itself when the L1 fee falls back. No money is lost, and it is not paid twice.
- Going back to 0.1.5, the data still opens. Mind these:
  - A judge who joined a guild or pressed "Follow the new version" in this version should not add a network in 0.1.5: it would carry the guild's covenant to the new network as your own.
  - Engaging again in 0.1.5 with the date left as it is is refused, being earlier than the one already there; with the same or a later date it sends one transaction on every network again, each with its own fee.
  - A transaction that moves an old key's balance and is not on chain yet cannot be sent again, and a message hidden from the judge shows as the two lines it was sent as.
  - Ruling drafts saved in this version are not seen by 0.1.5, which shows only the one saved before the upgrade.
  - Do not let both versions write the same data at the same time.

### Sending ETH, and fees

- On the judge window's "Wallet" page, each network under "Gas balance" has a "Send ETH" key: it sends the current key's ETH to another address, or all of it. The address is typed twice, once for one in the address book or a seat on this machine. On the command line it is `wallet-send`, for all three seats. ETH only, and once on chain it cannot be taken back.
- When all the ETH is sent on a network that also charges an L1 data fee, such as Base or OP Mainnet, twice that fee is set aside; what is not used stays with the key it came from. If it does hang, sending "All" again replaces it at a higher price: slightly less arrives, and it never pays twice. Moving an old key's balance works the same way.
- The gas limit of every transaction is one and a half times the nodes' estimate, with no other ceiling; the app used to refuse one with a very large estimate. Clearing a delegation goes by the estimate too, no longer a fixed 50,000.
- When there is too little to bridge or to send, the message gives what is needed and what is held in ETH.
- When "All" is sent over the bridge and hangs, "Resend with higher fees" replaces it at a higher price, with the amount reckoned anew at the current fee; it used to have to wait until the fee fell back.
- For ETH withdrawn from OP Mainnet or Base, when the transaction that starts or proves it is sent again at a higher fee, proving and collecting still follow; the app used to go on waiting for the first one.

### Sending, and sending again

- Each transaction is recorded on this machine before a node is given it, so after a power cut it can still be found; one that cannot be written to disk is not sent. One that no node had goes out when you do the same thing again, and never pays twice.
- Accepting, ruling, leaving, advancing and drawing: pressed again while the first is still on its way, the app waits for that one and sends no second.
- When the network had dropped a transaction and one node still counted it, the next one used to skip that nonce and never got on chain; it now takes the empty one. Before a transaction is sent again or raised, the app checks that no earlier nonce is empty; if one is, nothing is sent, and it says which one and what to do. A take-up request imported for a key change is checked the same way.
- A transaction the network dropped can be sent again once two nodes say they do not have it; every node used to have to answer. A raise that reached no node can be raised again, and whichever one gets on chain first ends the wait.
- A transaction that moves an old key's balance, and others the old key sent before a key change, can be sent again when they do not get on chain, as long as that key is on this machine.
- Pending entries that are already on chain leave the queue and the rest are sent in the same go; the whole batch used to be refused.
- Putting on chain and checking a ledger are no longer refused now and then because the nodes stand a few blocks apart; on Arbitrum One, nodes less than two minutes behind no longer count as disagreeing.

### Key changes and identities

- The confirmation has a new part, "Transactions on each chain": how many go out on each network, about what fee, and how much either key is short. The shortfall already has a fifth added, so topping up by that much is enough. A network that could not be read says "The fee was not read".
- **When a judge who has published a judge document changes keys, the document is now published again on every network, at the cost of one more transaction on each.** It used to go to the ledger root chain only, and nothing said that the other networks lacked it. Where it did not arrive, "Covenant › Publish" names the network, and it can be sent again.
- Deleting an identity keeps a key that another identity on this machine still uses. An identity whose current key has no backup cannot be deleted, and the message says which backup to make first.
- When another machine writes this data (also after a restore from a whole-machine backup), Settings > "Command line and AI control" says that it is read-only here and which key to press.
- Restoring from an archive no longer brings up "The ledger has not been opened." by mistake, and the yellow bar about a failed reading goes away once a check has passed.

### Guild engagements

- Whether a member qualifies is decided only by the on-chain entry with which they took up the current covenant; their whole ledger is no longer read. One node that is out of quota or answers wrongly no longer makes a network fail; on OP Mainnet and Base, no retry could get through before.
- Engaging again sends only to the networks that lack it. Where the same engagement is already there, nothing is sent and no fee is paid, and the confirmation names those networks. Every try used to send one more transaction on each network.
- Reading each network has a time limit: not done in time, it starts over once; still not done, the app says which network, whether it stopped at the roster or at the checks, and that nothing was sent, and "Engage again" makes it up. It used to be able to stay "In progress" without an end. Meanwhile the lower left says which network it is on, such as "Reading · Ethereum mainnet 1/3".
- The default term is a year, and the date can be typed; when the date changes, the fee is worked out again. With a new date earlier than the end of the engagement in force, the confirmation says when that one ends and that the date cannot be earlier.
- When the covenant has a new version, the roster has changed or a member has a new key, and in the last 30 days of the term (from halfway, if it is shorter than 60 days) and after it ends, "Panels" says on which network and what differs, and "Notifications" tells you once. The app never sends it again by itself; press "Engage again".
- Pressing "Engage" before the fee is worked out now still sends to every network; it used to send to the first one only, with no word of it.
- The expiry of the earlier roster is read from the chain, so it is right on a new computer too; if it cannot be read, nothing is engaged.

### Covenants, quotes and draws

- A venue that takes several tokens on several networks reads as one quote when the terms are the same, with each token and network on its own line. Only where a term such as a rate or a window differs, or the same token is charged another amount on another network, are there more, and what differs is named.
- When a covenant version has not reached a network, the "Covenant" publish page and the guild's page have a "Send missing" key: it sends the same version to the networks that lack it, and no new version is made.
- Where the same venue has a different acceptance on different networks, each goes by its own; all of them used to go by the network listed first in the covenant.
- A guild draws judges for the venues it has engaged: once engaged, a venue is still drawn for after its quotes are taken out of the covenant. The estimate of a draw also allows for cases that change judges many times.
- While a guild has no case waiting for a draw, each network is checked about every 12 seconds instead of at every block; when one is waiting, it follows the blocks as before.
- "MIKNAH - Service contract" can be added and engaged on the test networks Sepolia, OP Sepolia and Base Sepolia; it is not on a mainnet yet. Its cases call the two sides "Provider" and "Payer" and list each claim to rule; a guild's "Record a complaint" also takes the complaint files its app writes.
- After following a guild's new covenant it says "Now following the new version", no longer "Joined the guild".
- The covenant draft no longer says it was changed elsewhere when it was not.

### Cases and accepting them

- With the app open, on whatever page, a new case shows within half a minute or so, and automatic acceptance follows as soon; it could take about five minutes before. A guild sees its members' new cases just as fast.
- Neither the window nor the command line accepts a case whose fixed quote is not the one you published, and the case page says why. One you have already accepted has "Leave case" beside it, and "Notifications" reminds you of the time left to leave rather than to rule. A case whose quote could not be checked can still be accepted by hand.
- When automatic acceptance counts the cases in hand, one that could not be read takes a place too, so no more are accepted than you allow; a case with several seats takes one.
- When a network was not read this time, its cases stay listed as last read, and the page says so; they no longer vanish from the table. Automatic acceptance, reminders and withdrawals go only by what was read this time. Before the cases have been read, the three tabs show no figures, no longer 0.
- An account someone made with a copy of the contract's code, naming you as judge, is no longer taken for a case, and no longer stops automatic acceptance on the command line as a whole.
- Where your covenant declares data for a custom venue, the case page has a "Venue data" group that lists it as the contract has it now. The case table and Home name the venue under the parties.
- When a guild looks at a member's cases, a case with several seats counts once, and one whose fixed quote is not the one the member published no longer counts as nearly due.

### Evidence and rulings

- Files saved from case messages, evidence and the case file, and those the other side sent that are in an exported archive, are marked as coming from outside, so the system asks before they are first opened; one that cannot be marked is not saved. On Linux they are saved without permission to run.
- For a message record handed in as evidence, the details page has a "Messages" part. For each message it says whether the signature is a member's of this case, whether this machine had received it, and whether the file it names is in the evidence. A record that was changed says "Message record failed verification"; one that lacks the binding of a sending key says "The binding of a sending key is missing; cannot be checked", which does not mean it was changed: ask the party to hand it in again. One not yet added to this case's evidence says that it can be checked once added.
- What could not be read says "Can't be read right now", no longer "Not received", "No evidence yet" or "No submissions", and changes by itself once it is read.
- In a case with several seats, each seat keeps its own ruling draft; the later one saved used to replace the earlier.
- When a ruling was not sent, the app says "The ruling was not sent" and why. One that was sent but has no receipt yet is said to be sent.
- After a verifier's key change, a report submitted with the old key can be filed in the case too; the app used to say it had not been submitted. A report signed anew after the change also counts once among those still to submit.
- When another address had registered the same evidence manifest first, the evidence line of a ruling named that address; fixed: it names the party.

### Case messages

- A party can hide a message to everyone from the judge, if the party's app supports it. The judge's side has one line for it, such as "Sent address information · Hidden from the judge"; when a party later hands in the original as evidence, it is checked against that line.
- Case messages work at every venue whose contract names its parties' roles, no longer at ERAVON alone.
- After a party's key change, the messages they sent before are still shown as theirs, no longer marked "Former judge".
- When you turn case messages on or off, or add or remove a relay or file server, and no relay takes it, the app says that it was not sent and why for each relay; the setting is kept, and doing it again sends it. It used to show success.
- When you close or open receiving for a case and the others were not notified, that line says so and the notice can be sent again. A message that has arrived is no longer marked as not delivered because another attempt to send it failed.
- A half-written file left when the command line fetched messages no longer stops the archive from being exported.

### Nodes, networks and the window

- Records given by a log index node are used as given, not checked one by one against the nodes, and reading is much faster. What an entry says is still proved by its hash and signatures, and amounts and seats are still read from the contracts; a record the index leaves out goes unnoticed.
- A node that once says it lacks a method is asked again after a few seconds, no longer left out for a day. A node that does not say which network it is on is asked once in an action.
- When you add a network the app has no built-in deployment for, the start block of an ERAVON venue is found by itself; it used to be left for you to enter. If the contract is not on that network, a start block you enter is not written into the covenant either. When a step cannot be read back and there is no log index node, the message suggests adding one and trying again.
- Update checks: two Ethereum nodes giving the same answer are enough.
- When the command line or another program writes data (an engagement, a covenant draft, a roster draft and the like), an open window takes it up by itself in about ten seconds, or at once when you press sync at the lower left. Changes you have not saved are kept as before, and the page says that it was changed elsewhere. Sync also reads again the cases, declarations and lists the page shows.
- "Withdraw" names the network that was not read this time, and the total reads "without" it. While a declaration on the "Broker" page waits for the other side's consent, the page looks for it every minute.
- In the case tables for shares and dues, "Verdict" is the first column; in a narrow window "Segment applied" and "Case fees" are inside the row, and a click opens it.
- While "Create the judge ledger" is grey, the page says that the book is being read; when it cannot be read, it names the network and has "Retry".
- The "Appearance" page in Settings is now called "Display", and the row in it that picks light or dark is called "Appearance", no longer "Theme". With the light appearance over a dark desktop, the small text of the sidebar can be read.

### Command line and AI access

- New verb `wallet-send`: `--to`, `--to-again`, `--amount` or `--all on`; `--estimate on` only prices it. Refused `eth-send.address`, `eth-send.self`, `eth-send.again`, `eth-send.reverted`, and `bridge.zero`, `bridge.short`, `bridge.all-unsettled`.
- `judge-succeed`, `roster-succeed` and `papers-service-migrate` take `--estimate on`: for each network how many transactions, about what fee, and what each key is short (`newShort`, `oldShort`). When a key change stops on a network because the new key cannot pay and the old key still has ETH there, `why` has `next=succession-sweep --chain <chain id>`; otherwise `fundTo` as before.
- `panel-engage`: each row of `chains` may have `already` (the same engagement is there, nothing was sent) and `error`; for the ledger root chain it is also in `sent.already`. A network that could not be reached answers `owed` with `error`; only a network without the venue answers `absent`. It no longer answers `ledger-no-lineage`: a member who could not be read is `ledger-undecided`, and one with no entry for the current covenant on chain is `amanah-not-anchored`. When reading goes over its time limit it is refused `engage-late-roster` or `engage-late-check` with `chain=<chain id>`, and nothing was sent on that network.
- `panel-engage` without `--expires` means a year on. To make up a missing network on a later day, give the original time with `--expires`; without it the date moves on by a day, which is a new engagement, and it is sent on every network again. A date earlier than the engagement in force is refused `expires-before-panel-in-force`, and `next` in `detail` gives the least `--expires` it takes; when that cannot be read it answers `E_VENUE_READ`.
- `venue-accept` refuses a seat whose fixed quote does not match with `offers.quote-apart`, and nothing is sent. `venue-rule` checks the fixed quote and the acceptance before it signs, and refuses `resolve.quote`, `resolve.no-share` or `resolve.accept`, as the window does.
- `venue-discover` lists only seats their contracts answer for; if some were not read, they are in `unread` and the answer is `E_VENUE_READ`. `venue-accept-auto` answers `seat-unread` for a seat it could not read and still decides the others, and `maxOpen` counts cases; `venue-withdraw --all` and `venue-payout --all` give each one not read a row of its own, with `ok` `false`.
- `verdict-draft` takes `--seat`: where several seats of a case have drafts, say which.
- `duty` has a new item, `engaged`: a guild's engagement that is out of date or near its end; `subject` is the venue and network, `detail` what differs. The `detail` of a `window` row says what the time is for: `ruling`, `moves-clock` or `resign`.
- `anchor` has two more members: `held`, the entries that left the queue because they are on chain, and `owed`, those still to send; through the desktop (`--home`) too.
- `amanah-publish` also answers `next` when a network was not reached: `chain-align --fix on`, which sends the same version there; running `amanah-publish` again may make another version and cost another fee.
- New reasons: `E_NONCE_GAP` (exit 1), an earlier nonce is still empty, `detail` has `nextNonce= nonce=`, and nothing was sent; `in-the-way` of `E_SEND`, an earlier transfer of the whole balance is still in the way and this price was not enough to replace it, `txHash` names it, and each try raises the price; `send-unkept` (`E_STORE`), this machine could not record the transaction and it was not sent; `received-unmarked`, the file could not be marked as coming from outside and was not saved; `align.standard-absent` and `align.standard-unread`, a standard venue given a start block whose contract is not on the new network, or could not be checked there.
- `E_GAS_OVER_CAP` now means only that the nodes' estimate is larger than a transaction can carry. When another machine writes the data, a command with `--home` answers `E_HOME_OTHER_MACHINE` (exit 1); it used to answer `E_DESKTOP`.
- Each item of `judge-evidence-list` has `letters`, `unverified` and `unverifiedWhy` (a record that lacks a binding says `E_MSG_TRANSCRIPT_UNBOUND`); when this machine's record of the messages cannot be read, `state` is `unread`, where it used to be `missing`; a `state` of `missing` with a `why` of `E_MSG_CHAIN_UNREAD` means that the case's members have not been read yet, not that nothing came.
- `judge-message-list` and `judge-message-inbox` have `hidden` on a hidden message. `judge-message-fetch` answers `E_EV_UNSAVED` when the folder cannot be written to; it used to answer `E_MSG_FILE_NAME`.
- `judge-settings-messages` and the verbs that add or remove a relay or file server have `why` in each item of `published`; when no relay took it they refuse with `E_MSG_RELAY_DOWN`, `E_MSG_RELAY_REFUSED` or `E_MSG_AUTH_REFUSED`, where they used to answer `ok`.
- Each item of `amounts` in `quality` has `of` where a venue has both a deposit and a claimed amount: `deposit` or `claimed`. `unread` in answers that read the chain no longer has `NO_RECEIPT`, `LOG_NOT_IN_RECEIPT` or `NO_TX_HASH`.
- AI access: every parameter says what it is and what kind of value it takes, and all the required ones are listed; a whole number is taken as a number or as text; `now` left out is this machine's clock; on connecting, the order the tools are used in is given. A parameter that takes a path needs an absolute one, and a relative path is refused.
- MCP's `serverInfo.version` answers `0.1.6`.

### Not verified yet

Tried on public testnets since 0.1.5:

- Accepting, ruling and withdrawing on the new ERAVON contract; showing the text to be published before a ruling is issued; not accepting a case automatically when its quote does not match; refusing to publish a declaration whose payout address is a wallet; the split on Sepolia, and a guild's own share.
- Engaging: a first time, again unchanged with nothing sent, and with one network cut off and made up afterwards; and what the pages for cases, evidence, withdrawing and rulings show while nodes are cut off.
- Cases of the MIKNAH service contract: accepted and withdrawn on Sepolia, OP Sepolia and Base Sepolia, drawn by a guild on Base Sepolia, and ruled on OP Sepolia.
- From the command line: putting a batch on chain (with some entries already there), a key change, sending a dropped transaction again, and replacing a hanging transfer of all the ETH.

Not tried there yet:

- Replacing a hanging transfer of all the ETH has been tried twice, and each time only one was paid. Those two hung because their price was held down; one that hangs because the L1 fee itself rose has not come up yet. The same replacement for an old key's balance has been tested against simulated nodes only; that for "All" over the bridge has not been tested on its own.
- Refusing to accept by hand a case whose fixed quote does not match, and leaving one already accepted; the notices that an engagement is out of date (that of a member's new key against simulated records only); and what follows when reading goes over its time limit. These have been tried in a local test environment only.
- Messages hidden from the judge have been tried once with ERAVON 0.1.6.1 itself, on one machine, and showed as they should. Checking the original message by message after it was handed in as evidence did not work; see the first item under "Known limitations".
- Marking received files as coming from outside has been tried on macOS; on Windows and Linux it has only passed automated tests.
- How much time engaging saves when members have long ledgers has not been measured, nor how long verifying shares takes on mainnet.
- Base as a built-in network; a judge adding a client on several networks, and making up a network it did not reach; finishing a key change that missed a network with only the new key at hand; checking a dispatch note when the judge's ledger is on an added network.
- These cases of the split: on OP Sepolia; settling again after a party could not be paid; a withdrawal that went through without its settlement; a share past its first segment.

### Known limitations

- **A message record handed in by ERAVON 0.1.6.1 or earlier may lack the binding of a sending key, and its messages cannot be checked one by one; ask the party to upgrade to ERAVON 0.1.7 and hand it in again.** ERAVON 0.1.7 checks a record first, and says why instead of handing in one that cannot be checked.
- For a seat whose key was changed to one that does not come from the recovery phrase, "Backup status" still says "Recovery phrase confirmed", although the phrase does not bring that key back: export its key file as well.
- For a judge who had a covenant of their own and joined a guild later, adding a network does not carry their own covenant to it.
- In the English window, the progress of an engagement at the lower left can lose the count at its end when the network's name is long.
- What 0.1.5 lists still holds, with one change: case messages are no longer limited to standard venues.

## 0.1.5.3

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.5.2.

This version mainly mends a guild's engagements: members are checked without reading their whole ledgers, one failing node no longer brings a network down, engaging again makes up only the networks that lack it, the default term is a year, and you are told when an engagement is out of date. Besides that, a venue's quotes read as one, and the app says plainly when a node was not read or a ruling was not sent.

### Upgrading from 0.1.5.2

- Install over the old version; local data is used as it is, and nothing has to be done by hand. With "Receive preview releases" on, checking for updates in 0.1.5.2 offers this version. If you come from an earlier version, read the upgrade notes of the versions below as well.
- **Guilds should check whether their engagements have expired.** In 0.1.5.2 and earlier the default term was one day: an engagement made without changing the date expired the next day, and new cases cannot draw from it. After upgrading, look for a notice under "Panels" and press "Engage again".
- **A judge who has seen "Ruling did not land; anchored through the registry instead" should open that case and check.** The app used to say this when a ruling failed, although the registry held no such ruling; fixed. If the case is not ruled yet, send the ruling again before its deadline.
- Published covenants need not be published again.
- Going back to 0.1.5.2, the data still opens. Engaging again there with the date left as it is is refused, being earlier than the one already there; with the same or a later date it sends one transaction on every network again, each with its own fee. Do not let both versions write the same data at the same time.

### Guild engagements

- Whether a member qualifies is decided only by the on-chain entry with which they took up the current covenant; their whole ledger is no longer read.
- One node that is out of quota or answers wrongly no longer makes a network fail. On OP Mainnet and Base, no retry could get through before.
- Engaging again sends only to the networks that lack it. Where the same engagement is already there, nothing is sent and no fee is paid, and the confirmation names those networks. In 0.1.5.2 and earlier, every try sent one more transaction on each network.
- A network that did not take it is named with the reason, and "Engage again" makes it up. While engaging, the lower left says which network it is on, and whether it is reading or broadcasting.
- The default term is a year, and the date can be typed; when the date changes, the fee is worked out again.
- When the covenant has a new version, the roster has changed or a member has a new key, and in the last 30 days of the term (from halfway, if it is shorter than 60 days) and after it ends, "Panels" says on which network and what differs, and "Notifications" tells you once. The app never sends it again by itself; press "Engage again".
- Pressing "Engage" before the fee is worked out now still sends to every network; it used to send to the first one only, with no word of it.

### Covenants and quotes

- A venue that takes several tokens on several networks reads as one quote when the terms are the same, with each token and network on its own line. Only where a term such as a rate or a window differs, or the same token is charged another amount on another network, are there more, and what differs is named.
- When a covenant version has not reached a network, the "Covenant" publish page and the guild's page have a "Send missing" key: it sends the same version to the networks that lack it, and no new version is made.

### Cases, evidence and rulings

- When a network was not read this time, its cases stay listed as last read, and the page says so; they no longer vanish from the table. Automatic acceptance, reminders and withdrawals go only by what was read this time.
- While a case's members have not been read from the chain, its evidence says "Can't be read right now" instead of "Not received", and changes by itself once they are read.
- When a ruling was not sent, the app says "The ruling was not sent" and why. One that was sent but has no receipt yet is said to be sent.

### Networks, wallet and settings

- "Withdraw" names the network that was not read this time, and the total reads "without" it.
- After a transaction is sent again at a higher fee, whichever one gets on chain first ends the wait; the older one is no longer waited for first.
- Checking a ledger is no longer refused now and then because the nodes stand a few blocks apart; it waits until two nodes have reached the block.
- When a step of adding a network cannot be read back and there is no log index node, the message suggests adding one and trying again.
- The "In progress" words at the lower left are more exact: following a guild's new version says "Follow the new version", no longer "Join guild", and collecting ETH bridged back says "Collect".
- "Appearance" in Settings is now called "Display".

### Command line and AI access

- `panel-engage`: each row of `chains` may have `already` (the same engagement is there, nothing was sent) and `error` (when a read failed: what was asked and what each node said); for the ledger root chain it is also in `sent.already`.
- `panel-engage` without `--expires` means a year on. To make up a missing network on a later day, give the original time with `--expires`; without it the date moves on by a day, which is a new engagement, and it is sent on every network again.
- `panel-engage` no longer answers `ledger-no-lineage`: a member who could not be read is `ledger-undecided`, and one with no entry for the current covenant on chain is `amanah-not-anchored`.
- `duty` has a new item, `engaged`: a guild's engagement that is out of date or near its end; `subject` is the venue and network, `detail` what differs.
- `amanah-publish` also answers `next` when a network was not reached: `chain-align --fix on`, which sends the same version there; running `amanah-publish` again may make another version and cost another fee.
- `judge-evidence-list`: a `state` of `missing` with a `why` of `E_MSG_CHAIN_UNREAD` means that the case's members have not been read yet, not that nothing came.

### Not verified yet

- The changes of this version have been tried in a local test environment only. The changed engagement has not been through a public testnet or a mainnet, and how much time it saves when members have long ledgers has not been measured.
- The notice of a member's new key has been tested against simulated records only; the other notices have been tried on a local chain.
- What 0.1.5.2 lists still holds.

### Known limitations

- **A message record handed in by ERAVON 0.1.6.1 or earlier may lack the binding of a sending key, and its messages cannot be checked one by one; ask the party to upgrade to ERAVON 0.1.7 and hand it in again.** ERAVON 0.1.7 checks a record first, and says why instead of handing in one that cannot be checked.
- The other items 0.1.5.2 lists still hold.

## 0.1.5.2

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.5.1.

This version can send the ETH held by the current key to another address, says before a key change how many transactions go out on each network and about what fee, and shows new cases within half a minute or so. It also mends deleting an identity, the acceptance setting of a guild's covenant, and several ways a transaction could fail to go out or hang.

### Upgrading from 0.1.5.1

- Install over the old version; local data is used as it is, and nothing has to be done by hand. With "Receive preview releases" on, checking for updates in 0.1.5.1 offers this version. If you come from an earlier version, read the upgrade notes of the versions below as well.
- **A guild that has used the app should check the acceptance in its current covenant.** When only "After draw" was changed ("Accept on draw" or "Offer first"), the change used not to be saved, with no word of it, and the covenant went out with the earlier setting; fixed. If the current version is wrong, correct it and publish again.
- **In 0.1.5.1 and earlier, do not delete an old identity after a key change; upgrade first.** Deleting could also remove a key that another identity on this machine still uses, or a current key with no backup; fixed. A key already removed comes back only from its recovery words or an exported key file.
- The four preset networks (Ethereum mainnet, Sepolia, OP Mainnet, Base) have four public nodes each. Where you never changed the nodes, the whole set is replaced the first time the data opens; where you did, nothing is touched.
- An old key's balance sent before the upgrade and hanging because the L1 fee rose: if 0.1.5.1 sent it, send it again (`succession-sweep` on the command line); if an earlier version did, this one does not recognise it, and it gets on chain by itself when the L1 fee falls back. No money is lost either way.
- A judge who joined a guild earlier sees "Venue data" on cases the guild drew only after the guild publishes its covenant again and the judge presses "Follow the new version".
- Going back to 0.1.5.1, the data still opens. A judge who joined a guild or pressed "Follow the new version" in this version should not add a network there: 0.1.5.1 would carry the guild's covenant to the new network as your own. Do not let both versions write the same data at the same time.

### Sending ETH, and fees

- On the judge window's "Wallet" page, each network under "Gas balance" has a "Send ETH" key: it sends the current key's ETH to another address, or all of it. The address is typed twice, once for one in the address book or a seat on this machine. On the command line it is `wallet-send`, for all three seats. ETH only, and once on chain it cannot be taken back.
- When all the ETH is sent on a network that also charges an L1 data fee, such as Base or OP Mainnet, twice that fee is set aside, so a rise of the L1 fee no longer strands it easily; what is not used stays with the key it came from. If it does hang, sending "All" again replaces it at a higher price: slightly less arrives, and it never pays twice. Moving an old key's balance works the same way.
- The gas limit of every transaction is one and a half times the nodes' estimate, with no other ceiling; the app used to refuse one with a very large estimate. Clearing a delegation used a fixed 50,000 and now goes by the estimate too.
- When there is too little to bridge or to send, the message gives what is needed and what is held in ETH, no longer as a long figure in the smallest unit.

### Putting on chain, and sending again

- A transaction cut off before any node had it, because the app was closed, goes out when you do the same thing again, and never pays twice; it used to wait for ever.
- When a transaction raised to a higher fee reached no node, it can be raised again.
- A transaction the network dropped can be sent again even when some node does not answer: two nodes saying they do not have it are enough. Every node used to have to answer.
- Pending entries that are already on chain leave the queue and the rest are sent in the same go; the whole batch used to be refused.
- Putting on chain is no longer refused now and then because two nodes stood one block apart.
- The first transaction the command line sent from a new data folder could be refused as `send-unkept`; fixed.

### Key changes and identities

- The confirmation has a new part, "Transactions on each chain": how many go out on each network, about what fee, and how much either key is short. The shortfall already has a fifth added, so topping up by that much is enough. A network that could not be read says "The fee was not read".
- **When a judge who has published a judge document changes keys, the document is now published again on every network, at the cost of one more transaction on each.** It used to go to the ledger root chain only, and nothing said that the other networks lacked it. Where it did not arrive, "Covenant › Publish" names the network, and it can be sent again.
- Deleting an identity keeps a key that another identity on this machine still uses. An identity whose current key has no backup cannot be deleted, and the message says which backup to make first.
- When another machine writes this data (also after a restore from a whole-machine backup), Settings > "Command line and AI control" says that it is read-only here and which key to press.
- Restoring from an archive no longer brings up "The ledger has not been opened." by mistake, and the yellow bar about a failed reading goes away once a check has passed.

### Cases and guilds

- With the app open, on whatever page, a new case shows within half a minute or so, and automatic acceptance follows as soon; it could take about five minutes before. A guild sees its members' new cases just as fast.
- While a guild has no case waiting for a draw, each network is checked about every 12 seconds instead of at every block; when one is waiting, it follows the blocks as before.
- Cases drawn by a guild have "Venue data" too. When you leave an ERAVON case before a dispute, the confirmation gives the amounts instead of only "By the venue's own rules".
- "MIKNAH - Service contract" can be added and engaged on the test networks Sepolia, OP Sepolia and Base Sepolia; it is not on a mainnet yet.
- In the case tables for shares and dues, "Verdict" is the first column; in a narrow window "Segment applied" and "Case fees" are inside the row, and a click opens it.

### Case messages and evidence

- When you turn case messages on or off, or add or remove a relay or file server, and no relay takes it, the app now says that it was not sent and why for each relay; the setting is kept, and doing it again sends it. It used to show success. Where only some did not take it, they are named.
- When a relay or file server cannot be reached, the message points to Settings > "Messages and notifications", no longer to "Network".
- A message record that lacks the binding of a sending key says "The binding of a sending key is missing; cannot be checked" and is no longer lumped together with changed records. It does not mean the record was changed; ask the party to hand it in again.
- A half-written file left when the command line fetched messages no longer stops the archive from being exported.

### Nodes and update checks

- Update checks: two Ethereum nodes giving the same answer are enough.
- Records given by a log index node are used as given, not checked one by one against the nodes. What an entry says is still proved by its hash and signatures, and amounts and seats are still read from the contracts; a record the index leaves out goes unnoticed.
- A node that once says it lacks a method is asked again after a few seconds, no longer left out for a day.
- A node that does not say which network it is on is asked once in an action, and no longer waited for at every step.

### Window

- The sync icon at the lower left now also reads again the cases, declarations and lists the page shows. While a declaration on the "Broker" page waits for the other side's consent, the page looks for it every minute.
- The covenant draft no longer says it was changed elsewhere when it was not.
- While "Create the judge ledger" is grey, the page says that the book is being read; when it cannot be read, it names the network and has "Retry".
- With the light appearance over a dark desktop, the small text of the sidebar can be read.

### Command line and AI access

- New verb `wallet-send`: `--to`, `--to-again`, `--amount` or `--all on`; `--estimate on` only prices it. Refused `eth-send.address`, `eth-send.self`, `eth-send.again`, `eth-send.reverted`, and `bridge.zero`, `bridge.short`, `bridge.all-unsettled`.
- `judge-succeed`, `roster-succeed` and `papers-service-migrate` take `--estimate on`: for each network how many transactions, about what fee, and what each key is short (`newShort`, `oldShort`).
- When a key change stops on a network because the new key cannot pay and the old key still has ETH there, `why` has `next=succession-sweep --chain <chain id>`; otherwise `fundTo` as before.
- `anchor` has two more members: `held`, the entries that left the queue because they are on chain, and `owed`, those still to send; through the desktop (`--home`) too.
- `E_SEND` has a new token, `in-the-way`: an earlier transfer of the whole balance is still in the way and this price was not enough to replace it; `txHash` names it, and each try raises the price.
- When another machine writes the data, a command with `--home` answers `E_HOME_OTHER_MACHINE` (exit 1); it used to answer `E_DESKTOP`.
- `judge-settings-messages` and the verbs that add or remove a relay or file server have `why` in each item of `published`; when no relay took it they refuse with `E_MSG_RELAY_DOWN`, `E_MSG_RELAY_REFUSED` or `E_MSG_AUTH_REFUSED`, where they used to answer `ok`.
- Each item of `judge-evidence-list` has `unverifiedWhy`; a record that lacks a binding says `E_MSG_TRANSCRIPT_UNBOUND`.
- `E_GAS_OVER_CAP` now means only that the nodes' estimate is larger than a transaction can carry.
- AI access: every parameter says what it is and what kind of value it takes, and all the required ones are listed; a whole number is taken as a number or as text; `now` left out is this machine's clock; on connecting, the order the tools are used in is given. A parameter that takes a path needs an absolute one, and a relative path is refused.

### Not verified yet

- Replacing a hanging transfer of all the ETH has been tried twice on Base Sepolia from the command line, and each time only one was paid. Those two hung because their price was held down; one that hangs because the L1 fee itself rose has not come up yet. The same replacement for an old key's balance has been tested against simulated nodes only.
- Also tried on public testnets, from the command line: putting a batch on chain (with some entries already there), a key change, and sending a dropped transaction again. What was changed after that (the gas limit for clearing a delegation, the shortfall and the hint of a key change) and the other changes of this version have been tested in a local test environment only.
- What 0.1.5.1 lists still holds, apart from what is named above as tried.

### Known limitations

- **If the binding of a sending key cannot be found at the moment a party hands in a message record, ERAVON 0.1.6.1 and earlier hand in a record without it, and its messages cannot be checked one by one; ask the party to hand it in again.** The next ERAVON version fixes this.
- For a seat whose key was changed to one that does not come from the recovery phrase, "Backup status" still says "Recovery phrase confirmed", although the phrase does not bring that key back: export its key file as well.
- For a judge who had a covenant of their own and joined a guild later, adding a network does not carry their own covenant to it.
- When a withdrawal of "All" over the bridge hangs because the fee rose, doing it again cannot replace it; it waits until the fee falls back.
- What 0.1.5.1 lists still holds, with one change: the MIKNAH service contract is now available on three test networks.

## 0.1.5.1

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.5.

Most of what this version mends is sending: a transaction no longer steps past an empty nonce, each one is recorded on this machine before it goes out, and the one that moves an old key's balance can be sent again. Files received from others are marked as coming from outside when they are saved, a message a party hides from the judge shows as one line, and a message record handed in as evidence is checked message by message.

### Upgrading from 0.1.5

- Install over the old version; local data is used as it is, and nothing has to be done by hand. No document or record has changed its format. With "Receive preview releases" on, checking for updates in 0.1.5 offers this version. If you come from an earlier version, read the upgrade notes of the versions below as well.
- **The earlier ERAVON contract is no longer listed under "Add venue" and "Engage a venue"; those who already use it go on as before.** Cases in progress on it are finished as usual, and a covenant that declares it can still change its quotes and publish new versions. If your published covenant has it and you removed it from the draft by mistake, "Add venue" still has its row; its quotes have to be written again. A guild whose covenant has quotes for it still has its row under "Engage a venue".
- **When you leave an ERAVON case before a dispute, the "How the case money is split" row of the confirmation now says "By the venue's own rules" instead of giving amounts.** The contract still decides the split, as before. To have the amounts back, change the covenant, press "Save draft" and publish a new version; cases taken after that show them. For a case you were drawn for by a guild, the row always has this general sentence, and publishing again does not change it.
- Saving a covenant draft in the window adds the app's own data declarations to the built-in venues; declarations you wrote stay as they are. The preview before publishing shows them.
- The succession books on OP Sepolia and Base Sepolia are now built in; an address you entered yourself is no longer used.
- Going back to 0.1.5: the data still opens, and drafts saved and covenants published by this version still work. A transaction that moves an old key's balance and is not on chain yet cannot be sent again in 0.1.5, and a message hidden from the judge shows there as the two lines it was sent as. Do not let both versions write the same data at the same time.

### Sending transactions

- When the network had dropped a transaction and one node still counted it, the next one used to skip that nonce and never got on chain; it now takes the empty one. This holds for registering, withdrawing, moving an old key's balance, draws, key changes and pending entries.
- Before a transaction is sent again, as it was or with higher fees, the app checks that no earlier nonce of the account is empty. If one is, nothing is sent, and it says which one and what to do. A take-up request imported for a key change is checked the same way, before anything is declared.
- Each transaction is recorded on this machine before a node is given it, so after a power cut it can still be found and sent again. One that no node takes leaves no record, and one that cannot be written to disk is not sent.
- A transaction that moves an old key's balance and does not get on chain can now be sent again, with its amount reckoned anew at the current fee. Other transactions the old key sent before a key change can be sent again after it too, as long as that key is on this machine.

### Files received, and evidence

- Files saved from case messages, evidence and the case file are marked as coming from outside, so the system asks before they are first opened; one that cannot be marked is not saved. On Linux they are saved without permission to run.
- For a message record handed in as evidence, the details page has a "Messages" part. For each message it says whether the signature is a member's of this case, whether this machine had received it, and whether the file it names is in the evidence. A record that was changed says "Message record failed verification".
- While you write a ruling, "Evidence" now tells apart being read, why it could not be read, and "No evidence yet".
- When this machine's own record of the messages cannot be read, evidence says "Cannot be checked yet" and no longer "Not received".
- When another address had registered the same evidence manifest first, the evidence line of a ruling named that address; fixed: it names the party.

### Case messages

- A party can hide a message to everyone from the judge, if the party's app supports it. The judge's conversation, list of conversations and system notification have one line for it, such as "Sent address information · Hidden from the judge"; when a party later hands in the original as evidence, it is checked against that line.
- Case messages work at every venue whose contract names its parties' roles, no longer at ERAVON alone.
- When you close or open receiving for a case and the others were not notified, that line says so and the notice can be sent again.
- A message that has arrived is no longer marked as not delivered because another attempt to send it failed.

### Cases and accepting them

- An account someone made with a copy of the contract's code, naming you as judge, is no longer taken for a case. It no longer leaves the page saying that some seats were not read, and no longer stops automatic acceptance on the command line as a whole. A guild does not pay for draws in such an account either.
- A case whose locked quote is not the one you published brings no reminder until you accept it; after that, the top of its page and its reminders say so.
- The case table and Home name the venue under the parties.
- Where your covenant declares data for a custom venue, the case page has a "Venue data" group that lists it as the contract has it now; a figure that could not be read says why.

### Guilds and networks

- A guild draws judges for the venues it has engaged: once engaged, a venue is still drawn for after its quotes are taken out of the covenant.
- When engaging a venue, the expiry of the earlier roster is read from the chain, so it is right on a new computer too; if it cannot be read, nothing is engaged.
- The estimate of a draw made before engaging also allows for cases that change judges many times.
- When you add a network the app has no built-in deployment for, the start block of an ERAVON venue is now found by itself; it used to be left for you to enter. If the contract is not on that network, a start block you enter is not written into the covenant either.
- When entries are put on chain on Arbitrum One, or the ledger is checked there, nodes less than two minutes behind no longer count as disagreeing.

### Command line

- New reason `E_NONCE_GAP` (exit 1): an earlier nonce is still empty; `detail` has `nextNonce= nonce=`, and nothing was sent.
- New tokens: `send-unkept` (`E_STORE`), this machine could not record the transaction and it was not sent; `received-unmarked`, the file could not be marked as coming from outside and was not saved; `align.standard-absent` and `align.standard-unread`, a standard venue given a start block whose contract is not on the new network, or could not be checked there.
- `venue-rule` checks the locked quote and the acceptance before it signs, and refuses `resolve.quote`, `resolve.no-share` or `resolve.accept`, as the window does.
- `venue-discover` lists only seats their contracts answer for; if some were not read, they are in `unread` and the answer is `E_VENUE_READ`. `venue-accept-auto` answers `seat-unread` for a seat it could not read and still decides the others; `venue-withdraw --all` and `venue-payout --all` give each one not read a row of its own, with `ok` `false`.
- `panel-engage` on a panel book judges `expires-before-panel-in-force` by the chain; when that cannot be read it answers `E_VENUE_READ`.
- `judge-message-list` and `judge-message-inbox` have `hidden` on a hidden message. Each item of `judge-evidence-list` has `letters` and `unverified`; when this machine's record of the messages cannot be read, `state` is `unread`, where it used to be `missing`.
- `judge-message-fetch` answers `E_EV_UNSAVED` when the folder cannot be written to; it used to answer `E_MSG_FILE_NAME`.

### Not verified yet

- Messages hidden from the judge have been tried once with ERAVON 0.1.6.1 itself, on one machine: the judge's side showed only the one line, as it should. Checking the original message by message after it was handed in as evidence did not work; see the first item under "Known limitations".
- Marking received files as coming from outside has been tried on macOS; on Windows and Linux it has only passed automated tests, not a trial on a real machine.
- The other changes have been tested in a local test environment only, not yet on a public testnet or on mainnet.
- What 0.1.5 lists still holds.

### Known limitations

- **If the binding of a sending key cannot be found at the moment a party hands in a message record (the directory station is unreachable, for example), ERAVON 0.1.6.1 and earlier still hand in a record that lacks the binding, and the judge's side shows "Message record failed verification". It does not mean the record was changed; ask the party to hand it in again.** The next ERAVON preview release fixes this.
- The app already knows the MIKNAH service contract, but it is not available on any network yet, so "Add venue" and "Engage a venue" do not list it for now.
- What 0.1.5 lists still holds, with one change: case messages are no longer limited to standard venues.

## 0.1.5

In this version the case page sends and receives case messages, checks and stores evidence, and reads the case file; broker shares and dues use a new form, and a public split contract can pay each party; with several networks in use, whatever was not read or not sent is named and can be made up; and ETH can be withdrawn from OP Mainnet and Base to mainnet. There are also fixes to key changes, withdrawals, reading the chain and the command line. It includes every change up to preview 0.1.4.3 and the fixes made after it; everything below is relative to 0.1.4.

**Both generations of the ERAVON contract are among the built-in venues, and one covenant can declare both. From its version 0.1.7 on, ERAVON will open new trades on the new contract: judges and guilds that have declared only the earlier one will not receive cases opened on the new one.** What to do is under "Upgrading from 0.1.4".

### Upgrading from 0.1.4

- Install over the old version; local data is used as it is. "Check for updates" in 0.1.4 offers this version. The formats of entries, covenants, rosters, judge documents and verifiers' papers are unchanged; only the broker and dues documents and the records of case messages and evidence are new.
- **To take cases on the new contract**: under "Covenant" press "Add venue" and add "ERAVON - Escrow", give it a quote under "Fees", and publish a new version; a guild also presses "Engage" for it once under "Panels". The earlier one is named "ERAVON - Escrow (earlier contract)"; keep it until its cases are finished.
- Judges who chose "Automatic (venue)" under Acceptance and have published a covenant: publish it again. The quotes 0.1.4 published may still say that cases are not taken automatically. The Covenant page and the "Notifications" page tell you when this is needed.
- **Broker and dues declarations published by 0.1.4 are no longer recognised.** For a case under one of them whose payout is not registered yet, the first withdrawal after upgrading registers the judge's own payout address, which cannot be changed afterwards; to have it split as declared, withdraw or press "Register early" in 0.1.4 first, then upgrade. To use declarations from now on, publish them again and add the clients again.
- **Before publishing a new declaration, upgrade every machine the judge uses; for a guild's declaration, its members upgrade first too.** An older version does not know the new declarations: it registers a first withdrawal to the judge's own payout address without saying so.
- Apart from that, judges, verifiers and guilds need not upgrade together. Evidence cited in a ruling is written in a new way: 0.1.4 shows it as a plain link, and the evidence the ruling lists is not affected. 0.1.4 does not receive case messages.
- What changes by itself after upgrading:
  - "Automatic (Desk)" accepts cases whenever the desk is open and unlocked, no longer only while the case page is shown; each acceptance pays its network fee as before.
  - A ruling made on an added network is also anchored once on the ledger root chain, for a second network fee. To do without it, turn off "Also anchor rulings on the ledger root chain" in Settings > Network. Rulings made before upgrading are not sent by themselves: they are listed in the "Cross-chain alignment check" and go out only when you press "Send missing".
  - Ethereum mainnet, Sepolia, OP Mainnet, Base and OP Sepolia ask a built-in log index (`logs.galeed.xyz`) for logs first; and in a home whose node list was never changed, Sepolia and OP Mainnet each gain one more built-in node. An existing home has them added the first time it is opened after upgrading; to do without them, remove them in Settings > Network, and they are not added again. A network whose nodes are all on this machine or a private network gets no log index.
  - A home that had added Base by hand keeps the registry and the nodes it was given.
  - A built-in token you had removed appears once more; remove it once again.
- Data restored from a whole-machine backup, copied from another machine, or taken in from a handover or an archive is read-only at first: it can be written once its ledger has been checked against the chain, and not without a network connection.
- Going back to 0.1.4: the data still opens, and what 0.1.4 does not know is kept as it is. Records of case messages and evidence are not shown; a withdrawal in flight has no "Prove" or "Collect" key; the new broker and dues documents are listed under "Unknown type" in the ledger check; and "Also anchor rulings on the ledger root chain" is always treated as on. While you have a new declaration, do not make a first withdrawal in 0.1.4, and do not use it to send a declaration that is not on chain yet. Once 0.1.4 has saved the home's settings, returning to this version adds the built-in log indexes and the new nodes once more, including any you had removed. Do not let both versions write the same data at the same time.

### The two ERAVON contracts, and automatic acceptance

- Among the built-in venues, the new contract is on Ethereum mainnet, OP Mainnet and Base and on the testnets Sepolia, OP Sepolia and Base Sepolia; the earlier one is on Ethereum mainnet, OP Mainnet, Base and Sepolia. Each has its own quote, and a case goes by the quote of the contract the buyer and seller opened it on. Cases in progress on the earlier contract are ruled and withdrawn as before.
- A guild engages each of the two separately, each with its own members and expiry.
- **Automatic acceptance now checks the quote**: a case is accepted by itself only when the quote fixed with it is the one you published. If its fee or deadline was changed, if an earlier quote was paired with a newer covenant, or if it could not be checked, it is not accepted automatically; "Offers" says why, and you can accept it by hand.
- With "Automatic (venue)", a case the venue did not accept can be accepted by hand in the window.
- When automatic acceptance fails, the case and the reason are named.
- "Overdue rulings" and "Lapsed" in a guild's member record no longer count cases whose quote is not the one the member published, and say how many there are; so does the report under "Admission".

### Case messages

- The case page has three tabs: "Overview", "Evidence" and "Messages". Under "Messages", the line "Everyone" is shared by the parties and the judges, and each party has a private line with the judge. Text and files can be sent; a file is encrypted before it goes to a file server, and when fetched it is kept only if its hash matches.
- Turn on "Receive case messages" in Settings > Messages and notifications, or press "Set up" on the "Messages" tab, to publish this seat's messaging address; until then nothing is received or sent. Relays and file servers can be added and removed.
- A case can be muted, or its receiving closed. New messages are listed first on the "Notifications" page and shown as system notifications. Nothing is received while locked; it is fetched after unlocking.
- A message that was not delivered is marked and can be sent again; a seat that is no longer in the case is told so when it sends one.
- After a key change, messages sent to the old key still arrive, in the same case.

### Evidence and the case file

- Evidence a party sends on the private line is checked in three ways: the files' hashes, the manifest opened with the receiving key, and that party's own record on chain. Only when all three match is it filed in the case and a receipt sent; otherwise the one that does not match is named.
- The "Evidence" tab groups items by party, verifier and this seat, each with a number, and says "Not received", "Checking evidence", "Not open" or what does not match, with the words the submitter put with it. Items can be saved to a folder one by one or all together; a verifier's pack can be added, or this seat can choose files and put them on chain.
- While writing a ruling, evidence can be inserted into the text by its number; when the ruling is issued, every item cited is checked to have been received.
- Each seat's governing document is recognised by its terms digest and shown as "Match" or "Not received"; "Check a file" compares a copy you have, and its answer, matching or not, stays on that row when you leave the page and come back.
- "Read case file" lists the files by pack: Markdown and plain text are shown, others are saved to a folder you choose. Each file's hash and length are checked before it opens.
- A ZIKARON kit inside sealed evidence can be located, and the reason is given when there is none.

### Cases and rulings

- Before a ruling is issued, the confirmation shows the text to be published and its length, and exactly that text is signed; once on chain it cannot be taken back. Checks that are not met but only warn each say what is missing.
- "Awaiting ruling" and its figure on Home count only disputed cases that wait for your ruling; a case nobody disputes is under "In progress".
- A case past its acceptance deadline is listed under "Ended" as "Expired", with no key to accept it. With no case in progress and offers waiting, the tile on Home reads "Offers" with their count.
- Two cases between the same parties can be told apart, and the case is named before a ruling is issued.
- Clicking another signed dispatch note on the dispatch page shows that note's contents; a draft not finished is kept when you go to another case and is there when you come back. Judges on several networks can sign dispatch notes for cases on an added network.

### Broker shares and dues

- Broker and dues declarations use a new form; its rules in full are `galeed.payout/1`. Judges and guilds can both publish them.
- A share can run in up to eight segments, counted from the day the client is added; the last can have no end. A case takes the segment of the day it was seated.
- Two payout methods: "Public split", where a contract on chain pays the broker, the guild and the case judge their shares and a guild can keep a "Guild share" of its own; or "Own contract", your own contract address, whose split GALEED does not check. An address that is a wallet and not a contract cannot be published.
- The public split contract is on Ethereum mainnet, Base and OP Mainnet, and on the testnets Sepolia, OP Sepolia and Base Sepolia; Settings > Network says for each network whether it is there.
- Replacing a declaration needs its broker's consent: the earlier one stays in force until the consent is on chain. The page estimates, as of now, which clients stay covered.
- A client can have several notes; the confirmation names the ones already there, and in the same case the earlier note decides.
- Checked before sending: a declaration the app itself cannot read back, a covenant that names no venue on this network, or a network without the public split contract, and nothing is sent.
- With several networks, a declaration goes to each one your covenant names a venue on, and an added client follows the declaration; a network it did not reach is named, and publishing the same again sends only what is missing. Opening a client shows the note's transaction, block and time on each network.
- Verification names the declaration each case falls under, the segment, and whether it was followed; if anything could not be read it draws no conclusion and says what.
- Only the last dues declaration counts; while its new period has not begun, cases seated in between owe no dues, and the confirmation says so.

### Withdrawing and settling

- For a case under a declaration, the first withdrawal registers the payout by the declaration on chain, also on a machine whose ledger stops before the declaration was published. For the public split, the split contract is opened first and registered only once its terms read back line by line as declared.
- After a withdrawal to a split contract, the desk settles it to each party, **for one more network fee**. The confirmation lists the fee of each step: opening, registering and withdrawing, settling.
- If the withdrawal went through and the settlement did not, the money is in the split contract: press "Settle" under "Split contract" in "Wallet", and do not withdraw again.
- A party that could not be paid is shown under "Could not be paid"; its part stays in the contract until a later settlement can pay it.
- When it cannot be decided where to register, nothing is registered or withdrawn and the reason is given. Only cases you have accepted count: one that names you and that you have not accepted makes no difference.
- A payout registered before the declaration is shown as "Not as declared". "Withdraw all" says when its fee total leaves out a row that could not be estimated.

### Several networks

- Base is a built-in network: choose it under "Add network" in Settings > Network, with its nodes, start block and log index filled in.
- Cases, the wallet, broker shares, dues, the member record and the figures read every network; one that did not read is named and the others are still listed. Two cases with the same number on different networks each carry the network's name and open separately.
- When something did not reach a network, Home and Settings > Network keep naming the network and what it lacks, and the guild page says "Not on … yet", until it is made up.
- "Pending" says which network each entry is waiting for and why it was not sent; a balance that is too low names the network and suggests the amount to fund it to.
- Adding a network stops at the step that did not go through and goes on with "Continue". Earlier keys with a key-change record or a balance on the new network are listed before you add it. After a guild adds a network, its next covenant version carries that network's venues and quotes.
- A home in test mode can add custom networks; it still cannot add the networks the app comes with.
- Before the judge document or the receiving binding is published, or a guild engages a venue, the networks, the number of transactions and the fee are shown; if one network fails, it is named, and the venue can be engaged again.
- Exporting an archive checks every network the ledger is recorded on, and writes nothing if one cannot be read.

### Bridging

- ETH on OP Mainnet and Base can be withdrawn to Ethereum mainnet over the official bridge: after starting it, wait a few days, then "Prove" and "Collect" on mainnet in turn, each paying gas; the mainnet balance is checked before it starts.
- Besides OP Mainnet, ETH can be deposited to Base and Arbitrum One when the home has them, and from Sepolia to OP Sepolia and Base Sepolia.

### Changing a key, and old keys

- A key change sends the succession to every network in the same run; a network it did not reach is named and can be finished later with "Finish now" under "Rotate signing key".
- Changing to a key on another device works through: a verifier's "Subscriptions" offers "Publish the list under the new key", a guild's new device fetches the roster in force, and a device that reads that it has already taken over a seat recognises the seat by itself.
- Money an old key receives after a key change is listed for each network under "Old keys' balances" in "Wallet" and can be sent on; the amount and the most the fee can be are shown first.
- A key that has been handed over but not yet taken up works as usual, and the page says who is to take it up; once taken up it says the key is retired and which key is in office, and it can no longer sign.
- If a later step was not completed (the judge document, the receiving binding, the case intake, the service list, a guild's roster, card and covenant), the app says which one and where to finish it. When the fee is not covered, the address, the network and the amount to fund it to are given.
- A key that has published a covenant or broker or dues documents of its own cannot take over another record; it is refused before anything is sent. A key that has taken over another identity's ledger cannot create a second one.

### Guilds and covenants

- A judge with no covenant of their own who joins a guild gets a judge document pointing to the guild's covenant, made and published by itself.
- When a guild has updated its covenant and a judge takes a case at a new venue with the old copy, the app says "The guild covenant was updated" and offers "Update the copy". Taking over the guild's covenant from the chain on a new computer brings back its standard venues and quotes.
- On the fees page, a venue whose fees are the same on several networks has one table, and a change there is made on all of them; where they differ, each is listed and saved on its own.
- A covenant's version number follows the one on chain. "Preview full text" shows the covenant as it will look once published, and its venues include the standard ones with their networks. A clause template can be saved under a new category.
- The guild's case page has an "Offers" tab; "Figures" counts cases nobody has accepted as offers, and a case drawn again as one case; amounts in a token that is not listed use the decimals read from the chain; and a member who could not be read is named.
- Opening a complaint fills in its first and last blocks, which can still be changed; the ledger comparison runs on the network of the case.
- For a guild that has changed keys, "Roster history" and the covenant's past versions list what each key published.

### Reading the chain, and local data

- Each network can have log index nodes: logs are asked of them first, and each log counts only once a reading node's receipt holds it.
- When a node keeps no receipts of old transactions, the others are read and the ledger still reads; when none has it, the network, each node and the transaction are named. A single node vouching for something, or answering "none", is treated as not read and said so, not taken as fact.
- When a node says it does not have a block yet, the app waits and asks again; a node that accepts the connection but never answers no longer holds things up for half a minute.
- With many records, an idle window uses almost no processor time and opens much faster. Reading from the network stops at once after changing nodes, switching seats or locking.
- Data restored from a backup becomes read-only at once; before this machine takes over writing, the end of the ledger is checked against the chain, and when the chain holds records this machine lacks, their number is shown. "Reconcile now" reads the chain when a network is set.
- A ledger entry's details show its full text. Opening a ruling that has no proof kit yet fetches it once.
- With two windows on one data folder, the one opened second can write as soon as you return to it after the first is closed.

### Updates and packages

- Settings > About has a new switch, "Receive preview releases": a preview release comes between two stable releases, has a four-part version number and no on-chain record; only its checksum is checked after download, and it is not downloaded automatically. It is off by default on a stable release; if you come from a preview release, your choice is kept.
- New command line packages for Linux servers (x86_64 and aarch64, statically linked, without a window): `galeed vault-init` makes the key store, and the verbs after it open it with `--passcode-file`.
- Linux can use Nix (x86_64 and aarch64, built from source); see the README. Thanks to @SakuraRainn for the contribution.
- The Windows installer is shown in English or Simplified Chinese, by the system's language.
- Every package now carries this app's own licences. The parts of `base/` whose copyright is Kaptonia's are dedicated to the public domain under CC0 1.0.

### Interface

- "Cancel", "Return", "Close" and similar keys of a sheet are all at its lower left, apart from the action keys on the right.
- Work in progress is shown by a thin track, replaced by a tick when it is done.
- A text that is only read keeps the numbers it is written with, and shows a dot for a list item and a bar for a quotation; a text field that is not full no longer scrolls, and its text is not covered by the toolbar.
- Search boxes match full case numbers and addresses; the search on the exit pass page also covers passes already issued.
- When a venue contract refuses a transaction, the name of its reason is shown. A refusal because a network could not be read says which network, and whether it has no node or could not be reached.
- "Sync failed" at the lower left goes away once that item reads again; an entry already in a block reads "Confirming".
- When adding a network is refused, the field at fault is scrolled into view. When the window cannot open because `GALEED_DATA` is not a full path, macOS and Windows show a box saying why.
- After restoring from a whole-machine backup, where old files that do not open were moved is kept on the Notifications page. Deleting a program key asks for confirmation first.

### Command line and AI apps

- New verbs: `judge-message-*` and `judge-settings-*` (case messages), `judge-evidence-*` (evidence), `split-release` (pays each party what a split contract holds), `log-index-add`, `log-index-remove`, `chain-bridge-next` (a withdrawal's next step) and `vault-init`. All but `vault-init` also work through `--home` and MCP.
- New flags: every verb that takes `--rpc` takes `--log-index <chain id>=<url>`, and every verb that opens the key store takes `--passcode-file`. `chain-bridge` also takes a withdrawal such as `--chain 10 --to-chain 1`; `--preset` of `chain-test` and `chain-add` also takes `base`; `chain-align` takes `--home-rulings on|off`; `succession-sweep` takes `--chain` and can be run again.
- **A switch takes `on` or `off` only**: `true`, `1` or anything else is misuse (exit 2), refused before a chain is read or anything is signed or sent. 0.1.4 took such a value as off, so `--estimate true` really sent.
- `endpoints-set` needs either `--rpc` or `--clear on`; with neither it is refused and no longer empties the node list.
- `referral-declare`, `referral-publish`, `referral-client-add` and `dues-declare` take new flags (`--segment`, `--split`, `--guild-bps`, `--guild-payee`); `--share-bps`, `--client-days` and `--consent-tx` are no longer taken. The answers of `payout-verify`, `payout-cases`, `referral-list` and `dues-list` changed with the new declarations; see `CLI-SCHEMA.md`.
- An action done only in part now answers `ok:false` with a named `reason`, its details kept. These used to answer `ok:true`: anchored but the proof kit was not taken (`E_ANCHOR_UNCAPTURED`, exit 3), withdrawing everything, fetching missing proof kits, filling token decimals, signing over several chains, and others. When the reasons differ the answer is `E_SOME_UNDONE`. When a withdrawal went through and its settlement did not, `venue-withdraw` also answers `ok:false` as a whole, with `says` the withdrawal that landed.
- Every row of `cases`, `wallet` and `submissions` names its network (`chain`), and a network that did not read is in `unreadOn`. `referral-list` and `dues-list` with neither `--issuer` nor `--chain`, and `subscriptions` and `token-fill`, read every network of the home; a subscription has one row for each network.
- `venue-withdraw` adds `paid` (which address, which token, how much) and `settled`. `venue-accept-auto` decides a seat whose quote does not match `quote-not-as-published` and sends nothing; `lapses` in `bench-report` leaves such a seat out and counts it in `quotesApart`.
- When a ruling is on chain but its evidence bundle was not kept, `venue-rule` answers `landed: true` and the transaction; the same command again only keeps the bundle and does not rule again.
- A command through the desktop (`--home`) that is cut off part-way because the desktop locked, quit or left that data folder answers `E_OUTCOME_LOST` (exit 4, `detail` the verb) and names the command to check with first; `E_DESKTOP` `CLOSED` is only for commands not begun and those that only read.
- Renamed refusals: a reading only one node vouched for answers `cases.single-source` (was `chain-read`, `venue-read` or `cases.chain-unread`); `venue-accept` with an old copy of an updated guild covenant answers `covenant-behind` (was `venue-not-declared`); contract code that could not be read answers `E_UNREACHABLE` with `registry-check.unavailable`, exit 4 (was `E_CODE_HASH` or `registry-check`, exit 1); a local data folder that cannot be found answers `E_NO_MACHINE`; a row to remove that is not listed answers `E_NOT_IN_LIST`; a failed write through the desktop answers `E_LANDING` or `E_OCCUPIED`; `papers-door` and `panel-engage` with a chain not read answer `door-undecided` and `ledger-undecided`.
- `judge-doc-publish` without `--entry` takes the latest covenant of the judge's own, or else the guild copy still followed; with neither it answers `E_NO_DOC_VERSION`, and with copies of several guilds `E_DOC_ENTRY_CHOICE`.
- `take-writer`, `account-receive` and `account-take-over` first check the ledger against the chain, and add `state` when it cannot be written yet. `init` answers `notAsked` when no chain was asked. `reconcile` answers `Audited` when a network is set. `papers-service-migrate` to a key that is not on this machine answers `after.republish` in place of `again` and `resigned`. `papers-pair-refusal` takes the single file exported for the judge, and then `--note` and `--pass` may be left out.
- Answers that read the chain have `unread`, naming each node that gave no reading; `sourcing` has one more value, `log-index`. A balance that is too low adds `fundTo`, the amount to fund the account to. When a proof kit cannot be taken because no node serves a method, the detail says `needs=<method>`.
- What a node, a proxy or the system said is written in ASCII in answers, a character that cannot be as `\u{…}`; `detail` names a network by its chain id.
- `audit` and `kit-fetch` can go without `--rpc` when the data folder keeps nodes. The command line with a home and no `--proxy` uses the proxy saved in Settings > Network. With the desktop open, `judgment-export --entry` also takes an entry ID. `rest-add` needs an API key only for Etherscan.
- MCP's `serverInfo.version` answers `0.1.5`.

### Fixes

- With Acceptance set to "Automatic (venue)", a judge's published covenant still said in its ERAVON quotes that cases are not taken automatically; fixed: the quotes always follow Acceptance.
- In a guild's covenant, when venues differed in how cases are taken, the Acceptance switch still showed the first venue's choice; fixed: neither side is then selected, and pressing one sets every venue to it.
- After a guild changed its fees, a ruling could not be written in the window for cases seated before the change, and one from the command line named the wrong covenant version; fixed: the quote fixed with the case tells which version applies.
- While a transaction of your address was not in a block yet, a registration or withdrawal sent after it could replace it; fixed: the next one takes the number after what still waits.
- With two networks, one that could not be reached or had too little balance kept entries waiting for the other from being anchored, or brought entries already on chain back under "Pending"; both fixed.
- A judge whose judge document listed two networks could not anchor on the first network from the desktop; fixed.
- A batch sent on an added network and dropped by it was never sent again; fixed.
- With an entry on one network and still waiting for another, Home read "All anchored"; fixed.
- After the nodes of an added network were replaced, an open window went on using the old ones; removing the last node of a second network cleared the nodes of the first; both fixed.
- Amounts on an added network were shown with the first network's tokens; fixed: each uses its own network's.
- While the window stayed open, a node that had once been rate-limited or cut off was no longer counted, so readings kept saying only one node vouched for them and some actions were refused; fixed.
- On OP-stack chains such as OP Mainnet, a ruling's proof kit could not be taken from a block holding deposit transactions; fixed.
- A signing key change that had succeeded was shown as failed, and after a key was changed elsewhere, entries already anchored in the background were reported as failed; both fixed.
- When nodes gave no receipt, a judge document already on chain was taken as not sent, and the receiving binding after it failed too; fixed.
- After rejoining a guild or publishing a new covenant, a judge document that did not follow was still reported as in step on every network; fixed: it is listed and put right.
- With the desktop open, a change made by one command could be written over by the next, such as a renamed contact; fixed.
- Choosing another draw key dropped the draw records of a guild's other networks, which were then scanned from the start; fixed.
- When another address registered the same evidence manifest on chain first, the party's own submission was no longer recognised; fixed.
- When a node refuses a log query as too wide, the range is halved and asked again, no longer relying on numbers in the refusal's words.
- The window froze while the chain was read before a ledger is created; fixed: it reads in the background and shows its progress.
- Seven refusals, among them a ruling the chain no longer accepts because its time has passed, said only "unknown cause"; fixed: each says why.

### Not verified yet

These have been tested in a local test environment, and not yet on a public testnet or on mainnet:

- Accepting, ruling and withdrawing on the new ERAVON contract; Base as a built-in network.
- Not accepting a case automatically when its quote does not match; refusing to publish a declaration whose payout address is a wallet; showing the text to be published before a ruling is issued.
- A judge adding a client on several networks; making up a network an added client did not reach; finishing a key change that missed a network with only the new key at hand.
- Checking a dispatch note when the judge's ledger is on an added network.
- These cases of the split: on Sepolia and OP Sepolia; settling again after a party could not be paid; a withdrawal that went through without its settlement; a share in several segments; a guild's own share.

Also, verifying shares on mainnet reads every record of the registry; how long that takes has not been measured.

### Known limitations

- Guilds in company mode cannot publish broker or dues documents yet.
- A replacement of a broker declaration is published on the first network only and is not carried to added networks.
- Receiving messages sent to an old key needs that key on this machine. Case messages work only for cases at standard venues and go through public relays and file servers; when those cannot be reached, a message stays on this machine and can be sent again.
- "Check a pass" in the window reads only the network of the case; when the judge's ledger has to be read from another network, it answers "Cannot decide".
- Bridging moves ETH only. A withdrawal takes a few days from start to collecting it and pays gas twice more on mainnet.
- On Windows this version has not been tested by hand on a real machine; it has only passed the installer's own checks in the packaging workflow. The Nix package has not been tried on a real machine; the public repository's tests only try to build it for x86_64.

## 0.1.4.3

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.4.2.

This version publishes broker and dues declarations again, in a new form: a share can run in segments, a public split contract can pay each party, and replacing a declaration needs the broker's consent. Cases, declarations and income on added networks now show on the pages and on the command line, for judges and guilds alike; and there are fixes to key changes, cases, case messages and adding a network.

### Upgrading from 0.1.4.2

- Install over the old version; local data is used as it is, and nothing has to be done by hand. The formats of entries, covenants, rosters, judge documents, case messages and verifiers' papers are unchanged; only the broker and dues documents are new. With "Receive preview releases" on, checking for updates in 0.1.4.2 offers this version. If you come from an earlier version, read the upgrade notes of the versions below as well.
- **Before publishing a new declaration, upgrade every machine the judge uses; for a guild's declaration, its members upgrade first too.** An older version does not know the new declarations: it registers a first withdrawal to the judge's own payout address without saying so, and a registered address cannot be changed.
- Going back to 0.1.4.2: the data still opens. 0.1.4.2 does not know the new broker and dues documents, and its ledger check lists them under "Unknown type"; while you have such a declaration, do not make a first withdrawal in 0.1.4.2, and do not use it to send a declaration that is not on chain yet. An identity without a name may be called by another seat's address again. Do not let both versions write the same data at the same time.

### Broker shares and dues

- Broker and dues declarations can be published again, by judges and guilds. They use a new form; its rules in full are `galeed.payout/1`.
- A share can run in up to eight segments, counted from the day the client is added; the last can have no end. A case takes the segment of the day it was seated.
- Two payout methods: "Public split", where a contract on chain pays the broker, the guild and the case judge their shares, or "Own contract", your own contract address as before, whose split GALEED does not check. With the public split a guild can keep a "Guild share" of its own.
- The public split contract is on Ethereum mainnet, Base and OP Mainnet, and on the testnets Sepolia, OP Sepolia and Base Sepolia. Base is not a built-in network; add it in Settings > Network first. Settings > Network says for each network whether the contract is there.
- Replacing a declaration needs its broker's consent: the earlier one stays in force until the consent is on chain. The page estimates, as of now, which clients stay covered.
- A client who already has an earlier note is no longer refused; the confirmation names that note, and in the same case the earlier note decides.
- Checked before sending: a declaration the app itself cannot read back, a covenant that names no venue on this network, or a network without the public split contract, and nothing is sent.
- Verification names the declaration each case falls under, the segment, and whether it was followed; if anything could not be read it draws no conclusion and says what.
- Only the last dues declaration counts. Once a new one is on chain, the one before covers no newly seated case; while the new period has not begun, cases seated in between owe no dues, and the confirmation says so.

### Withdrawing and settling

- For a case under a declaration, the first withdrawal registers the payout by the declaration on chain, also on a machine whose ledger stops before the declaration was published. For the public split, the split contract is opened first and registered only once its terms read back line by line as declared.
- After a withdrawal to a split contract, the desk settles it to each party, **for one more network fee**. The confirmation lists the fee of each step: opening, registering and withdrawing, settling.
- If the withdrawal went through and the settlement did not, the money is in the split contract: press Settle under "Split contract" in Wallet, and do not withdraw again. The command line then answers `ok:false` as a whole, with `says` the withdrawal that landed.
- A party that could not be paid is shown under "Could not be paid"; its part stays in the contract until a later settlement can pay it.
- When it cannot be decided where to register, nothing is registered or withdrawn and the reason is given. If this machine's ledger lacks the covenant the seat rests on, fetch the ledger first.
- A case that names you and that you have not accepted no longer blocks withdrawing the fee of a finished one.
- A payout registered before the declaration is shown as "Not as declared", no longer as following it.
- "Withdraw all" says when its fee total leaves out a row that could not be estimated.

### Several networks

- The Broker and dues pages and the guild's member record, cases and figures read every network, and a guild followed on an added network shows its declarations, income and verifiers. A network that did not read is named and the others are still listed.
- On the guild's case page, two cases with the same number on different networks each carry the network's name and open separately.
- When one network cannot be read, entries on the others still count as on chain; the ledger check names the one that was not read.
- Adding a network stops at the step that did not go through, says when a step was sent but not read back yet, and goes on with "Continue". After a guild adds a network, its next covenant version carries that network's venues and quotes. Earlier keys with a key-change record or a balance on the new network are listed before you add it.
- With no node on the first network, a document is refused instead of going out on another.
- One node alone saying "none" no longer counts as proof that a contract or a seat does not exist; it is treated as not read.

### Changing a key, and old keys

- After changing the signing key, messages sent to the old key still arrive, even if no relay could be reached during the change.
- A key change now sends the succession to every network in the same run; a network it did not reach is named and can be finished later. Before a new key publishes a broker or dues document, the succession is made up on that network first.
- A key that has been handed over but not yet taken up works as usual, and the page says who is to take it up; once taken up it says the key is retired and which key is in office, and it can no longer sign.
- A key that has published a covenant or broker or dues documents of its own cannot take over another record; it is refused before anything is sent.

### Cases, messages and evidence

- A case past its acceptance deadline is listed under "Ended" as "Expired", with no key to accept it, and is not accepted automatically. When automatic acceptance fails, the case and the reason are named.
- With no case in progress and offers waiting, the tile on Home reads "Offers" with their count.
- A seat that is no longer in a case is told so when it sends a message, instead of being asked to resend.
- A resent message, evidence notice or receipt that reached nobody is no longer shown as delivered. Case messages keep working when only one node can be used.
- When no relay can be reached, the evidence page says so instead of only "not received".
- Each case's evidence is saved in its own folder, and the folder offered next time no longer goes one level deeper.
- A dispatch note dropped on the task page is imported directly.

### Guilds and covenants

- The guild's case page has an "Offers" tab; "Figures" counts cases nobody has accepted as offers; and a case drawn again counts as one case.
- Opening a complaint fills in its first and last blocks, which can still be changed; the ledger comparison runs on the network of the case.
- Taking over the guild's covenant from the chain on a new computer brings back its standard venues and quotes. Where a guild changed only the quotes and not the text, the quote frozen with the case tells which version applies; when none matches, that is said.
- A guild that has published no roster and a guild that is retired are each named as such.

### Command line

- `referral-declare`, `referral-publish`, `referral-client-add` and `dues-declare` work again and take new flags (`--segment`, `--split`, `--guild-bps`, `--guild-payee`); `--share-bps`, `--client-days` and `--consent-tx` are no longer taken. `referral-client-add` takes `--estimate on`, which only estimates.
- `split-release` is new: it pays each party what a split contract holds; `--estimate on` only estimates.
- The answers of `payout-verify`, `payout-cases`, `referral-list` and `dues-list` changed with the new declarations; programs that read them have to follow, see `CLI-SCHEMA.md`.
- Every row of `cases`, `wallet` and `submissions` names its network (`chain`); a network that did not read is in `unreadOn` and the others are still listed.
- When a ruling is on chain but its evidence bundle was not kept, `venue-rule` answers `landed: true` and the transaction; the same command again only keeps the bundle and does not rule again.
- `amanah-publish` lists the acceptance settings it brought in line with the venue in `acceptanceSet`; `judge-message-lines` says in `inCase` whether this seat is still in the case.
- `panel-draw` draws on every network the guild has engaged on, and no longer answers done when one of them could not be read.
- After a command puts something on chain, the next command reads from that block on and no longer answers "not registered".
- The `detail` of an answer names a network by its chain id, whatever the interface language.

### Interface

- When a venue contract refuses a transaction, the name of its reason is shown instead of an eight-digit code alone.
- A refusal because a network could not be read says which network, and whether it has no node or could not be reached. A node is named by its host only.
- "Sync failed" at the lower left goes away once that item reads again; an entry already in a block reads "Confirming" and no longer counts as pending.
- Right after unlocking, the app says it is checking which window may write, no longer that another window is writing.
- OP Sepolia and Base Sepolia are shown by name. An identity without a name is called by the address of the seat opened first, and stays so.
- The seat report's title gives a date, and its conclusions are written in words.

### Not verified yet

- Shares, dues and the public split have been run end to end on local chains only, not from the desktop on a public network.
- Shares, dues and the public split use a new set of rules that has not been through a full round of checks yet.
- Verification on mainnet reads the whole registry; how long that takes has not been measured.

### Known limitations

- Broker and dues declarations published on a testnet with 0.1.4.2 or earlier are no longer recognised; to use them, publish them and add their clients again.
- A guild in company mode cannot publish broker and dues documents yet.
- A declaration that replaces another goes out on the first network only and is not carried to added ones.
- Receiving messages sent to an old key requires that key to be on this machine.

## 0.1.4.2

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.4.1.

This version is mainly about working on two or more networks: one that cannot be reached no longer holds up the others, what did not reach a network is named until it is made up, and a key change can be finished later. There are also fixes to key changes, evidence, the self-audit and the command line; an idle window uses almost no processor time; and Linux can use Nix. Publishing referral and dues declarations is paused from this version on.

### Upgrading from 0.1.4.1

- Install over the old version; local data is used as it is, and nothing has to be done by hand. With "Receive preview releases" on, checking for updates in 0.1.4.1 offers this version. If you come from 0.1.4, read the upgrade notes of 0.1.4.1 below as well.
- Judges, verifiers and guilds need not upgrade together: the formats of entries, covenants, rosters, judge documents, case messages and verifiers' papers are unchanged.
- **Publishing referral and dues declarations is paused; this is not a fault.** A new payout form is on its way, and until it arrives in a later version, publishing a declaration, adding a client, replacing a declaration, and publishing or stopping a dues declaration are greyed out, and the command line answers `payout-paused`. What is already published is read, verified, registered and withdrawn by as before; a dues declaration in force cannot be stopped in the meantime.
- Judges who chose "Automatic (Desk)": cases are now accepted whenever the desk is open and unlocked, no longer only while the case page is shown. Each acceptance pays its network fee as before.
- A ruling made on an added network is from now on also anchored once on the ledger root chain, for a second network fee. To do without it, turn off "Also anchor rulings on the ledger root chain" in Settings > Network. Rulings made before upgrading are not sent by themselves: they are listed in the "Cross-chain alignment check" and go out only when you press the key there.
- Sepolia and OP Mainnet each come with one more node. A home whose node list was never changed has it added the first time it is opened after upgrading; to do without it, remove it in Settings > Network, and it is not added again.
- A built-in token you had removed appears once more after upgrading; remove it once again.
- Going back to 0.1.4.1: the data still opens. 0.1.4.1 does not know "Also anchor rulings on the ledger root chain" and acts as if it were on; the setting is kept as it is. The record of what a network still lacks is not shown and is kept. Money an old key received after it was settled is not listed. Once 0.1.4.1 has saved the home's settings, returning to this version adds the new preset node once more if you had removed it. Do not let both versions write the same data at the same time.

### Several networks

- When something did not reach a network, Home and Settings > Network keep naming the network and what it lacks, and the guild page says "Not on … yet", until it is made up; when sending it again fails, the network, the item and the reason are named.
- A key change that could not reach a network can be finished later with "Finish now" under "Rotate signing key", or by running the same command again. The "Cross-chain alignment check" also reads which key each network goes by.
- The pending page says which network each entry is waiting for and why it was not sent; a balance that is too low names the network. A node that cannot be reached is no longer reported as missing from the settings.
- Judges can turn off "Also anchor rulings on the ledger root chain", and a ruling is then anchored only on the network of its case. Those who read only the ledger root chain, including a guild that has not added that network, will see gaps in the ledger.
- The sheet with which a guild engages a venue gives the expiry, one transaction on each network by name, and the total fee; if one fails, it says which. A custom venue can be engaged again.
- Before the judge document or the receiving binding is published, the networks, the number of transactions and the fee are shown.
- Exporting an archive checks every network the ledger is recorded on, and writes nothing if one cannot be read.

### Changing a key, and old keys

- Money an old key receives after a key change is listed for each network under "Old keys' balances" in Wallet and can be sent on; the amount and the most the fee can be are shown first.
- If a later step was not completed (the judge document, the receiving binding, the case intake, the service list, a guild's roster and card), the app says which one and where to finish it.
- When the fee of a key change is not covered, the address, the network and the amount to fund it to are given, with a margin.
- Switching to a key that has taken over another identity's ledger goes to that identity, and such a key cannot create a second ledger.
- After a guild changes its address, whichever of the roster, card and covenant has not been published from the new address is named, and the covenant's version number goes on from the last one.

### Cases and evidence

- The evidence list tells apart what was not received, what is being checked, what is not open yet and why a check failed, and shows the words the submitter put with it; an item not open yet is opened first, then saved.
- A ZIKARON kit inside sealed evidence can be located, and the reason is given when there is none. The ZIKARON folder a judge or guild saved is shown.
- Two cases between the same parties can be told apart, and the case is named before a ruling is issued.
- Clicking another signed dispatch note on the dispatch page shows that note's contents; a draft not finished is kept when you go to another case and is there when you come back.
- Judges on several networks can sign dispatch notes for cases on an added network.
- With "Automatic (venue)", a case the venue did not accept can be accepted by hand in the window.
- One message relay that cannot be reached no longer holds up every message.

### Guilds and covenants

- When a guild publishes its covenant, the version number follows the one on chain.
- "Preview full text" shows the covenant as it will look once published; a clause template can be saved under a new category.
- On the guild's case page, a member who could not be read is named instead of being shown as having no cases.
- A saved draft is no longer called unsaved, and writing the verifiers into a list keeps changes not saved yet.

### Ledger and reading the chain

- A ledger entry's details show its full text.
- With many records, an idle window uses almost no processor time and opens much faster; while another window is in front, background reading and reminders still run on time.
- Reading from the network stops at once after changing nodes, switching seats or locking.
- A node that accepts the connection but never answers no longer holds a command for half a minute.
- With two windows on one data folder, the one opened second can write as soon as you return to it after the first is closed.

### Packages

- Linux can use Nix (x86_64 and aarch64, built from source); see the README. Thanks to @SakuraRainn for the contribution.

### Interface

- When adding a network is refused, the field at fault is scrolled into view; a network without nodes says so instead of calling its nodes local or private.
- Restoring from a whole-machine backup no longer shows a red error; where old files that do not open were moved is kept on the Notifications page.
- A text field that is not full no longer scrolls, and its text is not covered by the toolbar; small text in the left bar is readable in dark mode.
- Deleting a program key asks for confirmation first; the result of "Self-check" is shown below its row.

### Command line and AI apps

- A command through the desktop (`--home`) that is cut off part-way because the desktop locked, quit or left that data folder answers `E_OUTCOME_LOST` (exit 4, `detail` the verb) and names the command to check with first; `E_DESKTOP` `CLOSED` is only for commands not begun and those that only read.
- New flag: `chain-align --home-rulings on|off`, the switch "Also anchor rulings on the ledger root chain". `chain-align` lists `moves` for guilds and verifiers too, and `rulings` for judges.
- Each row of `judge-evidence-list` has `note`, `opened` and `why`, and `state` has three more values, `checking`, `unmatched` and `unread`; the `evidence` of `judge-message-list` has `note` and `opened`. Saving an item not open yet is refused `E_EV_SEALED`.
- `referral-declare`, `referral-publish`, `referral-client-add` and `dues-declare` are refused `payout-paused`. A guild's `payout-cases` adds `unreadJudges`.
- `succession-sweep` can be run again: money the old key received since is sent on, and while the last transfer is not in a block it is refused `sweep-in-flight`.
- A balance that is too low adds `fundTo`, the amount to fund the account to. When a proof kit cannot be taken because no node serves a method, the detail says `needs=<method>`.
- With the desktop open, `judgment-export --entry` also takes an entry ID. `rest-add` needs an API key only for Etherscan; Blockscout and the like can go without.
- MCP's `serverInfo.version` answers `0.1.4.2`.

### Fixes

- With two networks, one that could not be reached or had too little balance kept entries waiting for the other from being anchored; fixed.
- A judge taking cases on two networks, whose judge document listed both, could not anchor on the first network from the desktop; fixed.
- While a network could not be reached, entries already anchored on it could show up again as pending; fixed.
- A batch sent on an added network and dropped by it was never sent again; fixed.
- Adding a network, the alignment check and background checks bypassed the log index and read the whole history from public nodes; fixed.
- After the nodes of an added network were replaced, an open window went on using the old ones; removing the last node of a second network cleared the nodes of the first; both fixed.
- A signing key change that had succeeded was shown with a red cross on its last step and no reason; fixed.
- When nodes gave no receipt, a judge document already on chain was taken as not sent, and the receiving binding after it failed too; fixed.
- After rejoining a guild or publishing a new covenant, a judge document that did not follow was still reported as in step on every network; fixed: it is listed and put right.
- With the desktop open, a change made by one command could be written over by the next, such as a renamed contact; fixed.
- Choosing another draw key dropped the draw records of a guild's other networks, which were then scanned from the start; fixed.
- The self-audit gave no report when a node kept no receipts of old transactions; fixed: it reports and names that node.
- After a ruling on an OP-stack network, the proof kit could be saved only if a node served original transactions; fixed. Reading the ledger right after anchoring also no longer reports a disagreement because a node gave a receipt that was not final yet.
- Amounts on an added network were shown with the first network's tokens; fixed: each uses its own network's.
- After the self-audit found every record on chain, Home and Notifications still said records were waiting; fixed.

### Known limitations

- On Windows this version has not been tested by hand on a real machine; it has only passed the installer's own checks in the packaging workflow.
- The Nix package has not been tried on a real machine; the public repository's tests only try to build it for x86_64.
- When a network is added to a home that already has referral or dues declarations, those declarations are still carried over to it.

## 0.1.4.1

A preview release: it has no on-chain record, and a download is checked against its checksum only (`SHA256SUMS.txt`). Everything below is relative to 0.1.4.

In this version the case page sends and receives messages, checks and stores evidence, and reads the case file in the app; logs are asked of a log index node first; ETH can be withdrawn from OP Mainnet and Base to mainnet; and there is a command line without a window for servers. There are also fixes to changing a key to another device, restoring from a backup and reading the chain.

### Upgrading from 0.1.4

- Install over the old version; local data is used as it is. 0.1.4 does not announce this version; download it from the release page.
- If you are a judge who chose "Automatic (venue)" under Acceptance and have already published your covenant, publish it again under Covenant > Publish after upgrading: the quotes 0.1.4 published may still say that cases are not taken automatically (see "Fixes"). The Covenant page and the "Notifications" page tell you when this is needed. Nothing else has to be done by hand.
- Judges, verifiers and guilds need not upgrade together: the formats of entries, covenants, rosters, judge documents and verifiers' papers are unchanged, and 0.1.4 reads what this version publishes. Evidence cited in a ruling is written in a new way: 0.1.4 shows it as a plain link and does not take it for a citation; the evidence the ruling lists is not affected. 0.1.4 does not receive case messages.
- Ethereum mainnet, Sepolia, OP Mainnet and OP Sepolia read logs through a built-in log index by default; an existing home has it added the first time it is opened after upgrading. To do without it, remove it in Settings > Network; it is not added again. A chain whose nodes are all on this machine or a private network gets none.
- Data restored from a whole-machine backup, copied from another machine, or taken in from a handover or an archive is read-only at first: after you press "Write from this machine" or take it in, it can be written once its ledger has been checked against the chain; without a network connection it cannot be written yet.
- Going back to 0.1.4: the data still opens. 0.1.4 does not read the two log index fields; once it has saved the home's settings, returning to this version adds the built-in log indexes again, including any you had removed. Records of case messages and evidence are not shown in 0.1.4 and are kept as they are. A withdrawal in flight has no "Prove" or "Collect" key in 0.1.4 and continues as usual once back on this version. Do not let both versions write the same data at the same time.

### Case messages

- The case page has three tabs: "Overview", "Evidence" and "Messages". Under "Messages", one line is shared by the parties and the judges, and each party has a private line with the judge. Text and files can be sent; a file is encrypted before it goes to a file server, and when fetched it is kept only if its hash matches.
- Turn on "Receive case messages" in Settings > Messages and notifications, or press "Set up" on the "Messages" tab, to publish this seat's messaging address; until then nothing is received or sent. Relays and file servers can be added and removed.
- A case can be muted, or its receiving closed. New messages are listed first on the "Notifications" page and shown as system notifications. Nothing is received while locked; it is fetched after unlocking.

### Evidence

- Evidence a party sends on the private line is checked in three ways: the files' hashes, the manifest opened with the receiving key, and that party's own record on chain. Only when all three match is it filed in the case and a receipt sent; otherwise the one that does not match is named.
- The "Evidence" tab groups items by party, verifier and this seat, each with a number; items can be saved to a folder one by one or all together. A verifier's pack can be added, or this seat can choose files and put them on chain.
- While writing a ruling, evidence can be inserted into the text by its number; when the ruling is issued, every item cited is checked to have been received.
- Each seat's governing document is recognised by its terms digest, and the ruling and case pages say whether it matches or has not been received; "Check a file" on the case page compares a copy you have.
- "Read case file" on the case page lists the files by pack: Markdown and plain text are shown, others are saved to a folder you choose. Each file's hash and length are checked before it opens.

### Network and reading the chain

- Each chain can have log index nodes: logs are asked of them first, and each log counts only once a reading node's receipt holds it; when a log index does not answer or gives something wrong, the nodes read the logs as before. When adding a network the app knows, the field is filled in, and can be changed or cleared.
- A home in test mode can add custom networks; it still cannot add the networks the app comes with.
- When a node says it does not have a block yet, the app waits and asks again instead of settling at once for a single node; a reading that is not used because only one node vouched for it says so.
- When the window cannot open because `GALEED_DATA` is not a full path, macOS and Windows show a box saying why.

### Bridging

- ETH on OP Mainnet and Base can be withdrawn to Ethereum mainnet over the official bridge: after starting it, wait a few days, then "Prove" and "Collect" on mainnet in turn, each paying gas; the mainnet balance is checked before it starts.
- Besides OP Mainnet, ETH can be deposited to Base and Arbitrum One when the home has them, and from Sepolia to OP Sepolia and Base Sepolia.

### Changing a key

- After a verifier's key is changed to one on another device, "Subscriptions" on the new device says a list is waiting to be published and offers "Publish the list under the new key"; the old device says on which device to do it. A change that succeeded is no longer reported as a key that cannot be found.
- After a guild's key is changed to one on another device, the new device fetches the roster in force, and comparing and publishing again go by it instead of an empty one.
- For a guild that has changed keys, the roster history and the covenant's past versions list what each key published.
- A device that reads that it has already taken over a seat recognises the seat by itself; a key change that stops part-way names the step it stopped at.

### Local data

- Data restored from a backup becomes read-only at once. Before this machine takes over writing, the app checks the end of the ledger against the chain, whether the data was restored, copied from another machine, or taken in from a handover or an archive. When the chain holds records this machine lacks, their number is shown, and nothing can be written until the ledger is fetched.
- "Reconcile now" reads the chain when a network is set, instead of checking this machine alone.

### Guilds and covenants

- A judge with no covenant of their own who joins a guild gets a judge document pointing to the guild's covenant, made and published by itself; if a chain did not take it, the chain and the place to send it again are named.
- When a guild has updated its covenant and a judge takes a case at a new venue with the old copy, the app says "The guild covenant was updated" and offers "Update the copy".
- Opening a ruling that has no proof kit yet fetches it once.

### Updates

- Settings > About has a new switch, "Receive preview releases": a preview release comes between two stable releases, has a four-part version number and no on-chain record; only its checksum is checked after download, and it is not downloaded automatically. It is on by default in this version; turned off, only stable releases are looked for.
- Checking for updates also recognises packages whose file name has `-preview` or `-stable` in it.

### Packages

- New command line packages for Linux servers (x86_64 and aarch64, statically linked, without a window): `galeed vault-init` makes the key store, and the verbs after it open it with `--passcode-file`.
- The Windows installer is shown in English or Simplified Chinese, by the system's language.
- Every package now carries this app's own licences. The parts of `base/` whose copyright is Kaptonia's are dedicated to the public domain under CC0 1.0.

### Interface

- "Cancel", "Back", "Close" and similar keys of a sheet are all at its lower left, apart from the action keys on the right.
- Search boxes match full case numbers and addresses; the search on the exit pass page also covers passes already issued.

### Command line and AI apps

- New verbs: `judge-message-*` and `judge-settings-*` (case messages), `judge-evidence-*` (evidence), `log-index-add`, `log-index-remove`, `chain-bridge-next` (a withdrawal's next step) and `vault-init`. All but `vault-init` also work through `--home` and MCP.
- New flags: every verb that takes `--rpc` takes `--log-index <chain id>=<url>`, and every verb that opens the key store takes `--passcode-file`. `chain-bridge` also takes a withdrawal such as `--chain 10 --to-chain 1`. `audit` and `kit-fetch` can go without `--rpc` when the data folder keeps nodes.
- An action done only in part now answers `ok:false` with a named `reason`, its details kept. These used to answer `ok:true`: anchored but the proof kit was not taken (`E_ANCHOR_UNCAPTURED`, exit 3), withdrawing everything, fetching missing proof kits, filling token decimals, signing over several chains, and others; when the reasons differ the answer is `E_SOME_UNDONE`.
- `sourcing` has one more value, `log-index`: a read of logs alone that a log index node served. Answers that read the chain have `unread`, naming each node that gave no reading.
- Renamed refusals: a reading only one node vouched for answers `cases.single-source` (was `chain-read`, `venue-read` or `cases.chain-unread`); `venue-accept` with an old copy of an updated guild covenant answers `covenant-behind` (was `venue-not-declared`); contract code that could not be read answers `E_UNREACHABLE` with `registry-check.unavailable`, exit 4 (was `E_CODE_HASH` or `registry-check`, exit 1); a local data folder that cannot be found answers `E_NO_MACHINE`; a row to remove that is not listed answers `E_NOT_IN_LIST`; a failed write through the desktop answers `E_LANDING` or `E_OCCUPIED`; `papers-door` and `panel-engage` with a chain not read answer `door-undecided` and `ledger-undecided`.
- `judge-doc-publish` without `--entry` takes the latest covenant of the judge's own, or else the guild copy still followed; with neither it answers `E_NO_DOC_VERSION`, and with copies of several guilds `E_DOC_ENTRY_CHOICE`.
- `take-writer`, `account-receive` and `account-take-over` first check the ledger against the chain, and add `state` when it cannot be written yet. The `publish` row of `duty` has one more `detail`, `studio.cross.accept`: the quotes in the published covenant do not follow its acceptance setting; publish it again with `amanah-publish`. `papers-subscriptions` adds `owed` when a list is waiting after a key change, and `owedUnread` when that could not be read. `init` answers `notAsked` when no chain was asked, the same through the desktop as when run directly. `chain-add` adds `gate.logIndexes`. `reconcile` answers `Audited` when a network is set.
- `papers-service-migrate` to a key that is not on this machine answers `after.republish` in place of `again` and `resigned`. `papers-pair-refusal` takes the single file exported for the judge, and then `--note` and `--pass` may be left out.
- The command line with a home and no `--proxy` uses the proxy saved in Settings > Network instead of following the system directly.
- MCP's `serverInfo.version` answers `0.1.4.1`.

### Fixes

- With Acceptance set to "Automatic (venue)", a judge's published covenant still said in its ERAVON quotes that cases are not taken automatically, so they were not taken on opening; fixed: the quotes always follow Acceptance. A covenant already published does not change by itself; publish it again.
- In a guild's covenant, when venues differed in how cases are taken, the Acceptance switch still showed the first venue's choice; fixed: neither side is then selected, and pressing one sets every venue to it.
- While the window stayed open, a node that had once been rate-limited or cut off was no longer counted, so readings kept saying only one node vouched for them and some actions were refused; fixed, and nothing has to be done again.
- On OP-stack chains such as OP Mainnet, a ruling's proof kit could not be taken from a block holding deposit transactions; fixed.
- The window froze while the chain was read before a ledger is created; fixed: it reads in the background and shows its progress.
- After a key was changed elsewhere, entries already anchored in the background were reported as failed; fixed.
- When another address registered the same evidence manifest on chain first, the party's own submission was no longer recognised; fixed.
- When a node refuses a log query as too wide, the range is halved and asked again, no longer relying on numbers in the refusal's words.
- Seven refusals, among them a ruling the chain no longer accepts because its time has passed, said only "unknown cause"; fixed: each says why.

### Known limitations

- On Windows this version has not been tested by hand on a real machine; it has only passed the installer's own checks in the packaging workflow.
- Bridging moves ETH only. A withdrawal takes a few days from start to collecting it and pays gas twice more on mainnet.
- Case messages work only for cases at standard venues and go through public relays and file servers; when those cannot be reached, a message stays on this machine and can be sent again.

## 0.1.4

This version adds checking for and downloading updates, a Windows installer, bridging ETH from the network page and an address book. On OP-stack chains such as OP Mainnet, a transaction's fee now includes its L1 data fee, and the start block may be left blank when adding a network. Also a set of fixes to waiting for transactions to land and to the wallet.

### Upgrading from 0.1.3

- Install over the old version; local data is used as it is. The formats of settings, identity records, the send queue, wallet settings and saved names are unchanged. Names given to addresses in 0.1.3 are in the address book after upgrading.
- Entry, covenant, roster and registry formats are unchanged: judges, validators and guilds need not upgrade together.
- The built-in networks' nodes are the same as in 0.1.3, and an existing home keeps the nodes it saved.
- Moving from the zip to the installer on Windows: if "Enable the galeed command" was turned on in the old version, turn it off first, then quit, delete the unpacked folder and run the installer. The machine data is in `%LOCALAPPDATA%\galeed-desk\` and does not need to move.
- Going back to 0.1.3: 0.1.3 does not know the two update switches and keeps them as they are; it does not read the downloaded update in the machine folder; ETH deposits in flight are not shown in 0.1.3 and are judged again as usual once back on 0.1.4.

### Checking for and downloading updates

- Settings > About has an update card. "Check for updates" looks for a release higher than this one; when there is one it says "Version … is available" and "Download update" downloads it. "Install" appears only once the package is downloaded and verified, and hands the package (or its folder) to the system for you to install.
- "Check for updates automatically" is on by default. While it is on, each time the app opens it connects, after unlocking, to Galeed's release page on GitHub (the release list of `kaptonia/galeed`), and again every 24 hours after that; verifying a downloaded package reads Ethereum mainnet. Requests carry only the fixed `User-Agent: GALEED` and go through the proxy in Settings > Network. Turned off, the app no longer connects to the release page on its own, only when you press "Check for updates". The command line and MCP never connect.
- "Download updates automatically" is off by default and can be turned on only while automatic checking is on: when a new version is found, it is downloaded and verified in the background.
- A downloaded package passes two checks before it can be installed: it matches its line in that release's `SHA256SUMS.txt`, and the publisher's record of that release, anchored on Ethereum mainnet, names it with that digest. Failing either, it is deleted. When mainnet cannot be read, the package is kept as not yet verified and "Try again" checks it again.
- "Cancel" stops a download and deletes what was received. A verified package can still be installed after a restart; one not verified is deleted the next time the app opens; only the latest is kept.
- Finding a new version and having one downloaded and verified each show a notification.

### Windows installer

- New installer `GALEED-0.1.4-windows-x86_64.msi`: it installs for all users of the machine (`Program Files\Galeed`, with administrator rights) or for yourself only (`%LOCALAPPDATA%\Apps\Galeed`); the Start menu has "Galeed"; the "附加任务" (Additional Tasks) page has "添加到 PATH" (Add to PATH) and "创建桌面快捷方式" (Create a desktop shortcut), both checked by default; to upgrade, install the new version, which keeps both choices, and a lower version does not install over a higher one; uninstalling in Settings › Apps removes the programs, the shortcuts and the `PATH` entry and leaves the machine data. "Enable the galeed command" in Settings > Command line and AI control knows the installed copy: "Provided by the installed package" when the installer added it to `PATH`, otherwise "The command is not on PATH; run the installer again to add it". The zip is still provided. first proposed by @yihtseu in #1

### Network

- On OP-stack chains such as OP Mainnet, the app reads the L1 data fee for the transaction about to be sent and counts it in the fee cap, the balance check, the confirmation card and a resend's offer; if the data fee cannot be read, nothing is sent. Chains without a data fee, such as Ethereum mainnet, are as before.
- Bridging ETH: the network page's Ethereum mainnet group has "Bridge to OP" beside its "Gas balance" row, which deposits the current seat's signing key's ETH on mainnet to the same address on OP Mainnet over the OP official bridge. A grey key says why (the target chain is not added, the last deposit has not arrived yet, and so on). The deposit sheet estimates first and takes an amount or "All"; once sent, each deposit has a row under the group (signing and sending, waiting for confirmation, deposited, past the expected time, or arrival not completed) with "Copy transaction hash". While a deposit is in flight the network page judges it again every 30 seconds, and "Read chain" does too; mainnet's gas balance is read again once the deposit is confirmed, and an arrived deposit leaves the list and OP Mainnet's gas balance is read again.
- While waiting for a transaction to land, every node is asked in each round, and two nodes giving the same receipt count as landed; a node that hangs or keeps saying not yet no longer holds up the others.
- When adding a network or a custom network, the start block may be left blank: once the registry passes its check, the app finds the first block with the contract's code, every read agreed by several nodes. When it cannot, the field says why (the chain head could not be read, only one node answered, the nodes disagree, the nodes lack that block's history) and the start block becomes required. When adding a chain, a standard venue of the built-in table has its start block found the same way; where the new chain has no such contract, it still says "The chosen chain has no such contract at this address".

### Address book

- Judges and guilds have "Address book" on the Tools page, validators in the sidebar: the addresses this seat has named, which can be searched, added, renamed, moved to another address and deleted.
- In the details of a case, a member, a complaint, a verdict, a referral and a task, the party row shows the short address and the saved name and opens a sheet to name it or clear the name; a named address in a table shows its name.

### Wallet and notifications

- Once "Withdraw all" is sent, "Withdraw all results" below lists each row as "Skipped" or "Withdrawal failed" with why, or "Sent" with its transaction hash; it is cleared at the next wallet read.
- "Alerts" in the sidebar is now "Notifications", and its page is "Notification list"; the settings section formerly "Notifications" is now "Notification settings".

### Command line and AI apps

- New verbs `chain-bridge` (`--amount <ETH figure or all>`, `--estimate on` only estimates) and `chain-bridge-list` (`--scan on` scans recent blocks, `--tx` with `--chain` finds a deposit by its hash): bridging as in the window.
- New verbs `addrbook-list`, `addrbook-add`, `addrbook-rename`, `addrbook-readdress`, `addrbook-remove`: the address book.
- `chain-add` without `--from-block` takes the table's start block for a chain of the built-in table and finds it for other chains (answered as `gate.fromBlock`), or answers `align.start-unfound` with the reason; standard venues not found are listed in `gate.startNotFound`.
- `anchor-estimate`'s `cap`, the offers of `stuck` and `resend`, and the comparison for `resend --cap` include the L1 data fee.
- `cli-path` knows a copy installed by the Windows installer: it answers `provided` or `unsupported`.
- The new verbs work the same through `--home` and MCP; in MCP `chain-bridge` is marked as a tool that spends.

### Fixes

- While waiting for a transaction to land, a first node saying not yet stopped the others from being asked, and with one node behind or rate-limited a landed batch was reported as stuck and ready to resend; fixed (see Network).
- Closing the app midway through signing an automatic registration left that row at "Registering" for good; fixed: at the next wallet read, if the node holds no pending transaction and the row is still unregistered, it is registered again as usual.
- Changing "Withdrawal reminder" or "Register declared cases automatically" in the window could overwrite wallet settings the command line or the background had just written; fixed, only that setting changes.
- "Withdraw all" did not list a failed withdrawal, its results were never cleared, and single withdrawals piled up in them; fixed.
- Resuming a chain add, the steps used the matches saved earlier instead of the ones given this time; fixed.
- After a transaction landed, the network page kept that chain's gas balance from before sending; fixed, it is read again.
- On the command line, `stuck --tx` and `resend` used the default chain's nodes instead of those of the chain the transaction is on; fixed.
- On the command line, when sending found entries already on chain, taking them out of the send queue did not go by the entries several nodes agreed on, and a failed write was not reported; fixed.

### Known limits

- Bridging goes one way only, from Ethereum mainnet to OP Mainnet (on test networks, Sepolia to OP Sepolia); a test-mode home cannot add networks, so its "Bridge to OP" stays grey.
- The on-chain check of an update asks only the three built-in Ethereum mainnet nodes, which must all answer and agree; nodes set under Settings > Network are not used for it.
- The installer wizard is in Simplified Chinese only.

## 0.1.3

This version is mostly about adding a network: when a judge adds a chain there is one more step, filling in the new chain's matches for venues and for the tokens quotes are priced in, so venues and quotes also reach chains outside the built-in table (test networks, custom chains). The covenant page lists venues by chain and can put a venue on another chain, and the tokens page has a section per chain. Also a set of fixes to sending on several chains and to the command line.

### Upgrading from 0.1.2

- Install over the old version; this machine's data is used as it is. Settings, covenant drafts, the token table and the pending queue keep their format.
- Venues and quotes that 0.1.2 left behind on a chain it added are not filled in on their own after upgrading: open the venue on the covenant page, press "Add to …" on that chain's row under "Chains", fill in the matches into the draft, then publish a new version; on the command line use `amanah-draft-carry`.
- Entries and covenants keep their format: judges, verifiers and guilds need not upgrade together.
- Do not finish a half-added chain in 0.1.2: it does not know the matches this version keeps, and goes on without them.

### Adding a network

- When a judge seat adds a network, the sheet has one more step after the checks, for the new chain's matches: venues and the tokens quotes are priced in that have no match found on the new chain are listed one by one. A standard venue takes the block its code was deployed at on the new chain (the start block), an address venue takes its contract address on the new chain (checked to hold the same code as the original), a token takes its address on the new chain (checked to have the same decimals); anything left empty stays behind. With nothing to ask, the step says "Everything was found; nothing to fill in."
- Standard venues are known by their code, whatever chain they were declared on; for the token a quote is priced in, this machine's token table is searched first for the one token on the new chain with the same name and decimals, and when found nothing is asked.
- The matches filled in are kept with the sheet: reopened after an interruption, each cell is filled back and can be changed or cleared; once the chain is added, the new chain's tokens in use go into this machine's token table.
- While the sheet sends, each step is ticked as it lands; a step not sent says why.
- The "venues not carried over" line on the confirmation card points to "Add to …" on the covenant page after the chain is added.

### Covenant

- In a home with two or more chains, a venue's page has a "Chains" section: one row per chain, "Declared here" where the venue is, "The covenant on this chain does not have this venue yet" where it is not, with "Add to …" to put the venue and its quotes into the draft, filling in the new chain's matches on the same sheet; then publish a new version under "Publish".
- On the "Add venue" card, preset venues have a row per chain; on a chain outside the table that has no deployment, "Add" opens the same sheet of matches.
- "Add a custom venue" has a "chain" cell for the chain the venue is declared on; for an address venue the code is read on that chain first and the venue goes into the draft only once it matches. When the chosen chain has no such contract at that address, it says "The chosen chain has no such contract at this address" and keeps what was typed.

### Tokens

- The tokens page in Settings has a section per chain, each listing that chain's tokens and their kind, with "Add a token" at the end.
- A token opens a sheet: "Used in" (how many quotes use it), "Read on chain" (the decimals, or why they could not be read), its contract address and chain, and the keys "Remove…", "Change decimals" (for a token with typed decimals) and "Close".
- A token whose contract does not answer `decimals()` says "The contract at this address does not answer decimals()" instead of asking you to reconnect and try again.

### Command line and AI apps

- `chain-add` also takes `--standard-from-block <code hash>=<block>`, `--venue-address <old>=<new>` and `--token-address <old>=<new>` (each repeatable), the window's step of matches; its `plan` answers with `given` and `freshTokens`, and with `givenRefused` when a value given does not hold.
- A new verb `amanah-draft-carry` (`--root`, `--venue`, `--chain`, and the three flags above) puts a venue of the draft, with its quotes, on another chain.
- A new verb `token-list` (optionally `--root`, `--chain`) lists this machine's tokens by chain, with the quotes that use each.
- `token-decimals` on a token whose decimals were read on chain: the same number answers ok and changes nothing, a different one is refused as `token-decimals-mismatch` (before, both were refused as `token-decimals-bad`).
- Both new verbs work through `--home` and MCP as well.
- In MCP, a tool taking `home` also takes `root` when its verb takes `--root`.

### Several chains

- An answer of sending on every chain lists each chain once, as owed if any step for it was not sent.

### Fixes

- On a chain outside the built-in table (a test network, a custom chain), a covenant's standard venues and their quotes could not reach an added chain, and the window had no way to add them; fixed (see "Adding a network" and "Covenant").
- Carrying quotes to an added chain looked for the matching token only in the built-in token table, so with a test network or custom chain as the ledger root chain or the added chain no quote was carried; fixed, this machine's token table is searched.
- While adding a chain, only the first step showed as running and all steps were ticked together at the end; fixed.
- In a home with two or more chains, a new covenant version was anchored only on the ledger root chain, not on the added chains, and the alignment check reported it missing; fixed.
- In a home with two or more chains, after sending on every chain the row that landed on an added chain stayed in the pending queue: the window rewrote the queue and the settings every frame, stayed busy, and switches on the page did not respond; fixed.
- Working through the credential, giving `--data` with the home's own registry or start block for a chain the home added was refused as `network-fixed` unless `--vault` was given too; fixed.
- `--replay` pointing at a file that is not a recording (a number, an array, an empty object, an object of other keys) let the calls run and answered `E_UNREACHABLE` at the first question; fixed, it answers `E_UNREADABLE` before any call.
- The check before a token is removed now looks at each seat's latest published covenant and covenant drafts (the guild's included) on that chain: a token a published covenant uses cannot be removed, and quotes on other chains no longer hold it back; the sheet's "Used in" counts the same way.
- Engaging a panel when the chosen chain has no such contract at that address says why instead of the bare refusal name.
- The judge's home page and the dispatch page carried a "Receiving binding" item that could not be put away; changed: neither page shows it now, and the binding lives in the "Receiving binding" section under "Ledger check". In the checklist, a missing binding is a to-do rather than red; one that cannot be used or is not on this machine is still red and says why.
- Signing a dispatch note with no usable receiving binding for this seat shows the reason above the sign key, and "Go to receiving binding" opens that section under "Ledger check"; it is a reminder only, and signing goes on as before.
- "Fix basis" on the Alerts page did not change the page; fixed, it opens the covenant page.
- With a home outside the data folder, switching seats froze the window for about a second; fixed.
- Switching seats often showed "This machine could not keep what this read settled"; fixed, what was read before the switch is kept.

### Known limits

- An added network cannot be removed; a home in test mode cannot add a network.
- A guild's router is not carried when a chain is added.
- If, after every step of adding a chain is sent, reading the chain fails while the new chain's tokens are put into this machine's token table, the window has no way to try again; run `chain-add` for the same chain once more to put them in.
- Ciphertexts sealed to a 0.1.1 receiving key cannot be opened in this version.

## 0.1.2

Evidence is now sealed to a post-quantum hybrid receiving key (`courtevidence/2`); after upgrading, a judge publishes a receiving binding once more. Also: the place of this machine's data can be named by the environment variable `GALEED_DATA`, the network page lists the gas balance chain by chain, a command line verb reads the current receiving binding, and a set of multi-chain and command line fixes.

### Upgrading from 0.1.1

- Install over the old version; this machine's data is used as it is. With `GALEED_DATA` unset the data stays where it was.
- Receiving keys are now of the post-quantum hybrid kind (starting `age1pq`, 1,959 characters). A receiving binding published by 0.1.1 cannot be used in this version: the binding page, the judge's home page, the dispatch page and the checklist say so, and a verifier writing a report to it is refused by name. After upgrading, a judge presses "Publish receiving binding" once more (one transaction on chain). From 0.1.3 the home page no longer shows this item, and the dispatch page reminds only at signing (see the 0.1.3 "Fixes").
- Ciphertexts sealed to a 0.1.1 receiving key cannot be opened in this version. Before upgrading, open the sealed evidence still waiting with 0.1.1; files already opened into the case dossier stay there.
- Judges and verifiers upgrade together: 0.1.1 cannot seal to the new kind of receiving key, and 0.1.2 cannot seal to the old kind.
- For an identity imported from a private key or a key file, the receiving secret is generated at random the first time a receiving binding is published on this machine and kept in this machine's key store; a whole-machine backup carries it, a key file does not. An identity with a recovery phrase computes it from the phrase.
- After upgrading, do not open the same data with 0.1.1 again: it does not know the new bindings, and publishing a binding there sends one of the old kind over the new one.
- Evidence manifests are still written as `courtevidence/1`; manifests written by 0.1.1 are read as before, their digests unchanged.

### Evidence and receiving keys

- The evidence law is now `courtevidence/2`: receiving keys are of the post-quantum hybrid kind; a manifest's `spec` is read under either literal, and new manifests are still written as `courtevidence/1`.
- The receiving secret no longer comes from the signing key: an identity with a recovery phrase derives it from the phrase on a path of its own; an imported identity gets one generated at random, kept in this machine's key store, carried by whole-machine backup and restore, and deleted with the identity.
- Before a report is written the judge's receiving key is checked: not of the form, failing the modulus check, or holding a small-order point, each is refused by its own name (`report-recipient-form`, `report-recipient-modulus`, `report-recipient-small-order`), and nothing is encrypted or signed.
- When the current receiving binding cannot be used or is not on this machine, the binding page, the judge's home page, the dispatch page and the checklist say why and ask the judge to publish again (from 0.1.3 the home page no longer shows it, and the dispatch page reminds only at signing); with no receiving identity for this seat on this machine, opening sealed evidence is refused by name (`age-identity-unavailable`).
- The receiving binding cell shows the receiving key cut short, with one key to copy it whole.

### Local data and networks

- A new environment variable `GALEED_DATA`: set to a full folder path, it holds this machine's data for the window, the command line and MCP alike; unset or empty, nothing changes. The config copied for an AI app carries the variable.
- A `GALEED_DATA` that is not a full path keeps the window from opening and the command line answers `E_ARGS`; nothing is written.
- Each chain's group under Settings > Network has a "Gas balance" row, read on opening the page for any chain not read yet; fees, caps and transfers are said in their chain's unit (a bare number on a chain you added). The identity card's middle cell names the ledger root chain.

### Command line and AI apps

- A new verb `keybinding-current` reads the current receiving binding, answering `current`, `point` and `recipientShort`.
- `keybinding` and `papers-report-pack` also take `--recipient-file` (the key read from a file), through `--home` and MCP alike.
- The command line takes its nodes from the home's set of chains and registry: `--rpc` stands in only for the chain it points to, no `--chain` means the ledger root chain, and a chain the home does not hold is refused by name.
- A verb that starts a task answers only the task it started; `seat-switch` answers the seat it switched to (`seat`).
- A report refused at the gate answers with the gate's readings (`gate`); opening sealed evidence that only partly opens answers file by file (`rows`); `amanah-publish` answers with what was sent on each chain.

### Several chains

- An action pressed on the ledger root chain that is sent on every chain answers with each chain's result (`chains`, `owedOn`), and the window says when a chain was not reached.
- A broker declaration that replaces another (`--replaces`) goes only on the chain of the one it replaces; it is not sent on to every chain.
- When the exit gate cannot read a chain, it answers with that chain's own reason code instead of calling every failure unreachable.

### Interface

- The status line at the bottom left names the action you pressed ("In progress: Accept", "In progress: Withdraw").
- The "Guild" section of the settings is gone: "Automatic audit" and "Proof kits folder" moved to "Local data", and "Automatic audit"'s subtitle starts with "Current state:".
- A row that takes a file or a folder says "Choose a file or folder" on its key.
- In English the key change sheet widens to its content, every row, the note at the bottom and every key inside the card and whole; on the verifier's "Write report" page a few cards line up and "optional" is written one way.

### Fixes

- When the ledger root chain's id was larger than an added network's, no entry could be sent once the chain was added (`CHAIN_SHAPE`); fixed.
- For a verifier or guild seat with two or more chains, opening the alignment check, adding a network or pressing a key sent on every chain crashed the command line and the window while the ledger root chain's nodes could not be read; fixed.
- What was sent on each chain used to be dropped, and a chain not reached went unsaid; fixed (see "Several chains").
- Before a key is deleted, the binding check takes the current receiving binding that holds on chain, not the latest local one not yet anchored.
- The "Receiving binding" item on the home page, the dispatch page and the checklist shows the right state without visiting the ledger page first (from 0.1.3 the home page and the dispatch page no longer carry this item).
- Pressing "Fetch ledger" puts "Fetch ledger" on the status line.
- When a ledger is checked, entries signed and anchored by a retired key after it retired are left out everywhere.

### Known limits

- An added network cannot be removed; a home in test mode cannot add a network.
- A guild's router is not carried when a chain is added.
- Ciphertexts sealed to a 0.1.1 receiving key cannot be opened in this version.

## 0.1.1

From this release a home can work on several chains: besides its ledger root chain it can add networks, the covenant, judge document, rosters and cards it already has are carried over step by step, and from then on every chain is read and published together. The command line also catches up with what the desktop can do, addresses can be signed into a Zikaron identity, and a set of interface fixes.

### Upgrading from 0.1.0

- Install over the old version; your data is used as it is, with no step by hand.
- The app is named Galeed everywhere: on macOS it installs as `Galeed.app`. If you installed 0.1.0, delete the old `GALEED.app` from Applications. Package files are still named `GALEED-<version>-…`.
- A home's settings now keep one record per chain. The first time 0.1.1 opens a home as its writer, it rewrites the settings in the new form; 0.1.0 does not understand that form and would read the home as having no chain yet. After upgrading, do not open the same data with 0.1.0 again.
- A home 0.1.0 made on Sepolia is an ordinary home after the upgrade and can add networks; only a home made from 0.1.1 on with "Test mode" switched on in the wizard is in test mode.
- The "With a credential" credential and its program keys keep working.

### Several chains

- **Ledger root chain**: the network step of the first-run wizard lists two rows, "Ethereum mainnet" and "Custom", with a "Test mode" switch below. The chain chosen is the home's ledger root chain and never changes; every new entry is anchored on it. "Custom" adds a page for the network's details and nodes, and goes on only once the two required contracts, the registry and the succession book, check on that chain. Test mode makes the home on Sepolia, and it can never add networks. Making or importing an identity chooses the network the same way; on the command line `key-new` and `key-import` take the same network values and store the key only once the contracts check.
- **Add network**: "Add network" at the head of Settings > Network offers OP Mainnet as a preset, or a custom chain (it goes on only once the two required contracts check). Adding runs in steps: first the checks (required contracts; two nodes that answer and agree; no batch in flight in the pending queue; the ledger root chain passing the exit gate; gas for the current key on the new chain), then a confirmation card of fees estimated per transaction and grouped by chain, then this seat's set is sent to the new chain step by step, each step settled before the next; interrupted, it resumes from the first step not done. Venues the new chain does not have, and quotes whose token has no counterpart there, are named on the card and not carried over. A network once added cannot be removed.
- **Published on every chain**: a judge's covenant (with its venues and quotes), judge document, pause and resume, and referral and dues declarations; a guild's card, directory, covenant and guild status; a verifier's service list: each is now sent to every chain at once. Successions, migrations and every covenant version are anchored on every chain; a dispatch or resignation is anchored once more on its case's chain; a judgment is anchored by the venue on its case's chain, and when that is not the ledger root chain one more anchor goes on the ledger root chain. When one chain cannot be sent to for now, only that chain is owed, and the queue and the entry page name the chain and why.
- **Changing keys**: done once on each chain of the home; a chain not yet reached is named on the key-change card. On a chain added later, the succession book starts from the current key.
- **Read on every chain**: cases, reminders and notifications merge every chain, not sorted by chain; when one chain could not be read this time, the cases page names it and the others carry on. The exit gate reads every chain in parallel, and a chain that cannot be read only holds back the actions that touch it. A chain's name shows in two places only: a small tag in a case's details (not shown with a single chain) and the wallet page's gas balance, one line per chain.
- **Venues and engagements**: adding a venue adds it on every chain by default, and quotes are written on every chain; a guild engages once on every chain by default; a chain that lacks the venue is said. Panels are drawn only on the case's chain. Guilds and verifiers read a judge's ledger on each chain the judge document declares, and a chain that could not be read is named on the page.
- **Multi-chain alignment check**: with two or more chains the network page gains a card that compares this seat's set chain by chain; "Send n missing" fills what is missing in one go, and a directory member whose address on some chain does not resolve to their current key is named, for the guild to list again under the current address. On the command line, `chain-align`.
- **Asking the chains before making a home**: before a home is made with a key, every chain is asked whether that key has anchored entries; if it has, no second genesis is made and you are pointed to "Fetch ledger"; a chain that could not be asked is named.

### Networks and tokens

- Every preset network comes with three public nodes from different providers.
- The preset token table now covers Ethereum Mainnet, Sepolia (USDC, EURC, USDT, WETH, RPT), OP Mainnet, Base, Arbitrum One, Avalanche C-Chain, Polygon PoS, HyperEVM, X Layer and Monad; on a home with added chains the tokens page lets you pick the chain.

### Identities and seats

- The identity page of all three seats has "Sign this address into a Zikaron identity": enter the ZIKARON identity's address and sign a consent with this seat's key (once signed, it can't be withdrawn). On the command line, `face-consent`.
- Switching identity returns to the seat that identity last left; choosing the seat already in use no longer runs a seat switch. Renaming an identity also checks for a name already taken.
- Moving a data folder onto a file is refused.

### Command line and AI apps

- Verbs for adding chains: `chain-list`, `chain-test`, `chain-add`, `chain-remove` (always refused), `chain-align`; REST nodes: `rest-add`, `rest-remove`, `rest-mode`; the cap on questions per node: `log-asks`. On a home with added chains, a verb that takes `--chain` takes any chain of the home, the ledger root chain by default.
- Drafts and cards: a judge's covenant draft and card, a guild's roster and covenant drafts, and a guild's card draft each have a save and a read verb; saving mints no entry and sends nothing.
- What the desktop could do and the command line could not: writing the verifier list (`bench-write`), "Add judge" on a roster (`roster-judge-add`), "Add to roster" in an admission review, the router address (`router-set`) and the drawing key (`draw-key-set`), plus an estimate-only form for engagements and for referral and dues declarations, and a check-only form for verifier reports.
- `init` asks the chains first: a key that has already anchored entries on the named chain or on a chain of the home with nodes is refused (`E_ALREADY_ROOTED`).
- AI apps: every verb is a tool with the same rights as the command line, except `mcp` and the three done only on the desktop (`vault-reseal`, `key-words`, `key-primary`).
- A resend or fee bump that does not happen says why by name; `queue-entry` says on which chain an entry is still owed and why.

### Interface

- The judge's and the guild's "Tools" pages drop the "Name card" tab: the judge's card is on the covenant's "Publish" page, the guild's card on the "Roster" page. The "Current card" note is a multi-line block.
- The judge's "Guild" page: the "Covenant" tab shows the guild's card and covenant text, the "Fees" tab every venue's quotes; when "Join guild" cannot read, it says why (no roster or no covenant published, or the pointer or chain is wrong), and the "Read" button shows progress while reading and "Loaded" once done.
- The guild covenant page's "This guild has not published a covenant" is in plain grey.
- Card note rows are larger and centred in their cell; in a narrow window a file row keeps its title whole and shortens the file name.
- The covenant's "Fees" tab: a period left empty only outlines that box in red, and "Publish" still holds; an empty quote group shows only while that venue on that chain has no other quote.
- The reminders page drops the "Last batch" card.

### Fixes

- Catching up, an entry anchored outside the pending queue is recorded as anchored and no longer queued to be sent again.
- When a guild reads a member's ledger, entries the judge's retired key signed and anchored after handing off are no longer counted as the judge's.
- `seat-open` on the command line opens a seat it is already in but has not yet opened.

### Known limits

- A network once added cannot be removed; a home in test mode cannot add networks.
- A guild's router is not carried over to an added chain.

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
