# galeed.venue/1: the review record

The convergence of the venue interface (docs/galeed-venue-v1.md) is run
with venue seats: for each venue design in the family an independent
seat builds a Solidity implementation of the interface on that venue's
own documented flow, replays §8 against it, tests what §7 states beyond
the replay, and reads the venue's document against the interface for
every fact the members cannot carry. The interface is a family document
and freezes by no digest; a round closes when every seat's replay is
green and no reading of the text splits between seats.

## Rounds 1 to 3

Five seats (ERAVON, HOTAM, BOCHAN, MIKNAH, CHELEK) replayed the
interface three times as it took shape. Round one found twenty-three
items, chiefly members the desk would otherwise have had to compute
(clocks, assent, the frozen standing-orders word) and per-venue
exceptions in the desk design; the fold put every venue-owned fact in
the venue and every venue on one interface. Round two folded them and
round three settled the rung range in place of a bitmask, panel expiry
gating only the moment a panel is frozen into a case, and a party's
payment destination as a parameter of its own consent call. Every
seat's suite was green at the close of round three.

## Round 4: acceptance, and the replay as code

The interface gained `accept(caseId, seat)` and the `accepted` field
(§2.7): a venue may seat a judge before it has the judge's word and wait
on `accept` before it funds or starts its clocks; an expired offer
closes and never lapses; a declined offer is a resignation with
`accepted` zero. §8 became an abstract Foundry test
(`galeed-conformance/venue-replay/`) that every venue completes with
its own hooks, so that one reading of the replay measures all of them;
the harness was checked against a reference venue and against planted
faults before the round.

Five seats built anew on the fifteen-member text and its harness:

| seat | replay | own tests | shape |
|---|---|---|---|
| ERAVON | green | 33 | named judge, open offer with a clock, no draw; the v1 escrow rewritten on ERC-20 and on acceptance |
| HOTAM | green | 47 | drawn from an engaged panel, opens at `disputed`, redraws after a lapse, a required `extra` |
| BOCHAN | green | 46 | drawn, opens at `disputed`, panel frozen into the certification a suit is later brought on |
| MIKNAH | green | 53 | first seating an offer, later seatings on the relation with consent carried, a fallback bench drawn at a lapse |
| CHELEK | green | 52 | a container in four roles (party, committer, payout target, guild) at a conformant venue, refused as `accept`, `rule` and `resign` caller |

No seat left an assertion failing on a reading of the text; every seat
reports zero divergences from the interface as replayed. Folded from
their readings:

- `extraType()`, the fifteenth member: a venue that requires a
  non-empty `extra` (HOTAM's case file digest) could not be ruled at by
  a desk that learns no venue vocabulary; the type string mirrors
  `quoteType()`, `extra` is required exactly where the string is
  non-empty, and the replay tests both sides (§2.9, §5, §7.5, §8.1,
  §8.7).
- Consent is a property of the seating and never of the deployment;
  `accepted` records the venue's counting of it, by the judge's call or
  by the seating's form (§2.7, §7.17).
- A record from before the case existed is emitted under the case's
  `caseId` when the venue folds it in, and the commit window runs from
  the moment the case exists, before its first seat included (§2.8,
  §7.9).
- A panel's recording key need not equal any seat's `termsHash`, and
  the freezing moment may precede the case, at a record the case later
  opens under (§4).
- A seating that stands on a relationship before any claim reports the
  relationship's document with `rungs` zero (§2.3); a two-outcome
  appeal is a set with no order (§2.3); `advance` on a pair never
  seated is a seat with nothing due (§2.11).
- Desk design: `lapsed` is terminal and the red row for a ruling that
  lost the race to `advance` is stated as such; the acceptance desk and
  the unsolicited-case mark are scoped per seating, and the offer's
  deadline is stated as conditional on the venue's clock; the
  succession pass runs on judge and guild addresses only, parties and
  containers being compared at their frozen addresses (§五.1, §五.2,
  §五.10, §9.3, invariant 53).

What the seats found in the venue documents, each a sentence that
document must change and none a change to the interface:

- ERAVON (docs/eravon-v1-integration.md): the v1 dispute path runs with
  no judge consent, which §2.7 forbids on a `disputed` seat, so the flow
  gains an acceptance window in the signed terms; `termsDocHash` must
  split into `termsHash` and `amanahHash`; §7's anchoring word is the
  judgment's `entry_id` and not a case file hash; on-chain evidence
  attribution by party is gone, `by` claiming nothing.
- HOTAM (docs/venue-settlement-network.md): the seven facts §7.17
  requires are unstated; each class document must name the network
  terms document it runs under; the redraw serves from the frozen panel
  and never from a roster; the judge's consent is carried by the draw.
- BOCHAN (docs/venue-certification-bureau.md): succession never enters
  a venue, so wallets do not follow a successor bureau on chain; the
  standard names an ERC-20; the two rungs are a set with no order.
- MIKNAH (docs/venue-commercial-contracts.md): the subject reference is
  the relation and the claim is the pair `(caseId, seat)`; the residue
  pays the frozen funder table; the case file hash is a duty of the
  ledger entry the venue never checks; judge silence has three
  terminals; the standby premium and the periods begin at acceptance.
- CHELEK (docs/company-contract.md): the escrow residue cannot reach a
  seat's current holder from a venue; an escrow position does not travel
  with a sold seat; the activation check reads a number the activation
  call carries.

## Round 5: re-measurement on the folded text

The fold of round four added a member after the seats had measured, so
the five seats continued from their round-four builds on the
fifteen-member text and the harness as folded, one shot each.

| seat | replay | own tests | what the text moved |
|---|---|---|---|
| ERAVON | green | 38 | `extraType()` empty; `advance` on a pair never seated made silent (the one behavioural change of the round) |
| HOTAM | green | 52 | `extraType()` `(bytes32 caseFileHash)`; the length test already was the encoding test |
| BOCHAN | green | 55 | `extraType()` `(bytes32 caseFileHash)`, its document's case file hash now mechanical |
| MIKNAH | green | 62 | `extraType()` `(bytes32 caseFileHash)`, the document's mandatory case file hash now mechanical |
| CHELEK | green | 60 | the drawing fixture's `(uint16 splitBps)` carried on every rung; a certification record folded into a later suit |

Every seat at zero divergences; every failing assertion of the round
was a stale test or a test reading `block.timestamp` after a warp under
`via_ir`, and none was the venue's. The seats' second reading split on
one sentence and agreed on the rest; folded:

- §2.9: the type string names static types only, so a value tuple has
  one encoding and the length is tested with the decoding; the shape is
  one for the deployment and every rung carries it; the string bounds
  the shape and nothing more, a venue being free to refuse a value its
  own rules do not admit as it refuses a rung outside the range (the
  reading two seats took and the third conforms under; the strict
  reading would forbid every predicate over values, and the desk already
  reports a refused venue transaction).
- §2.8: the case exists when the venue records its `caseId`, its
  documentation stating the moment; the window closes once a seat has
  existed and every seat has ended, and a case that never seats anyone
  closes it at its own end.
- §4: a panel frozen into a record the case later opens under is tested
  for expiry at the record, and the case inherits it.
- Harness: the replay reads `accepted` on every seat it opens and
  follows the seat, so a venue whose seatings differ is measured per
  seating, with an optional hook for a consent-carried seating beside
  an offer path; `advance` on an unseated pair and a trailing byte past
  the named encoding are measured.

The seats' code lives outside the repository and binds nothing; the
interface text and the harness are what the rounds leave behind.

## Freeze

After round five the text gained the standing-consent path (§2.5, §2.7:
a quote field the judge publishes and the parties copy, pinned by
`quoteHash`, seats with consent carried); no member, event, field or
MUST moved, so the five seats' measurements stand, and the harness's
reference venue carries that path under the replay's per-seat reading.
On that state §10 names the interface's identity, the sha256 of
`galeed-conformance/venue-replay/src/IGaleedVenue.sol`:
`0x53e8be6a4b933d96ffef59f57cc62854c6f370fd525f55ea5388cf4bafccfa68`. The text itself at
the naming has sha256 `0xa3f0a6561b16ad0c9e8dbbbcf05d12e76376fd519e6c0950b1f297166a6dfbba`
(the text names the interface file's digest and cannot name its own).
From the naming a change to the ABI or to any MUST is `galeed.venue/2`.

Prose note after the naming: §2.4's parenthetical named the registry's ABI word `falavHash`; the registry was re-issued with the ABI word `amanahHash` (galeed-core, codeHash `0x5dcd6174…1b5b`), and the parenthetical now says so. No member and no MUST changed; the interface file and its sha256 are untouched.

Prose note after the naming: §2.4's first sentence named the registered word alone; with the roster law's pool form (`galeed.roster/1` §3.1 `guildTerms`, §7) the word a drawn pool seat carries is the `sha256` of the guild's pool text, and §2.4 now names both. No member and no MUST changed; the interface file and its sha256 are untouched.

Prose note after the naming: §2.5's parenthetical said a drawn seat is one for which nobody could copy a quote in advance; with the pool form (`galeed.roster/1` §7) a drawn pool seat's quote is the guild's, copied in advance from `guildTerms.quotes`, and the parenthetical now says a drawn seat reports zero where its guild published no quote for the venue. No member and no MUST changed; the interface file and its sha256 are untouched.

## Recast: the carried form, the entry bytes, and the panel book

**Why the text moved after its naming.** A pure-standard venue (ERAVON:
one immutable logic contract, one minimal-proxy instance per case, no
venue address before a case exists) showed a hole the interface left open
together with `galeed/1`: a judge's ruling transaction anchored the
judgment's `entry_id` and nothing else, so a judge could rule on chain,
keep the judgment's bytes, and stand `COMPLETE` under an audit of the
ledger the judge chose to publish. The judge ruled that both laws be
amended in place during the development period and re-named by the same
act, the superseded identities standing here. Three members changed and
one face moved: `rule(caseId, seat, entryId, rung, entry, extra)` and
`resign(caseId, seat, entryId, entry)` carry the entry's bytes and the
venue MUST test `sha256(entry) == entryId`; `Anchored(address indexed
sender, bytes32 indexed hash, bytes entry)` carries the bytes in its data,
which is the carried registry form `galeed/1` §9.1 now reads; and the
panel face MAY live on a panel book the venue's standard designates, so
§4 and §7.15 have three branches (never draws; draws from panels the venue
holds; draws from panels on the book, the venue's own `engage` reverting).
§2.2, §2.9, §2.10, §5, §7.10, §7.12, §7.15, §7.17 and steps 3, 7, 9, 9a and
12 of §8 follow. The replay gained the hook `panelBook()` for the third
branch and the hook `venueOf(caseId)` so that a per-case standard's every
call, read and log filter goes to the instance that holds the case, and it
now arms its log recorder before `deployVenue()` runs and reads its hooks
outside every `expectRevert` window.

**Five venue seats on the recast text.** Each seat received the amended
text, `galeed/1` §9.1 and §9.2, the roster law's pool clauses where it
drew, the replay harness, and one venue document of the seat's family,
and built its venue from those alone with the interface file and the
harness fixed: ERAVON (the pure standard: logic, CREATE2 instances through
the keyless deployer, a per-guild panel book designated by code, the
third branch, guild quote with standing consent, the seat's ledger per
instance); MIKNAH (judges named in the terms, list-and-pick, an offer
clock and the standing-consent field measured side by side, the first
branch); HOTAM (standing relationships, panels the venue holds, drawn
seats with consent carried, a redraw after a lapse from the frozen panel,
the second branch); BOCHAN (certifications freezing the panel at
issuance, suits drawn from the record's panel, an offer clock, a decline,
a reassignment after an expired offer, the second branch); and a
MIKNAH-style venue whose party is a CHELEK company container (every fact
about the party a parameter of its own consent call, the container
committing through its executed proposal, the first branch). Every seat's
replay passed, together with the seats' own tests (four, six, nine and
four beyond the replay), on the harness as it now reads; no seat modified
the interface file, the replay, or the reference venue.

**What the seats found, and what was folded.** In the harness, two
defects: the log recorder was armed after `deployVenue()`, so a per-case
standard that opens its first case while deploying lost its `Seated`;
and `panelTerms()` was evaluated inside `expectRevert` windows, where a
hook that makes an external call consumed the expectation. Both are
fixed. In the text, wording that read one way to a seat and another to
the author: §2.7's parenthetical read as a rule that every drawn seat
carries consent, which would forbid an offer at a drawing venue against
§2.2 and the roster law's §7, and now says "where the venue's rules take
the engagement as the member's word"; §3's "MUST accept any address"
against the zero sentinel of `accountOf`, now "any nonzero address"; §7.4
against §2.3's relationship seating; §2.5's `rungs == 0` gloss against
the same clause; §2.3's `amount` cell for a ladder whose every rung is a
split of the whole; §2.9 now spells the ABI form of the data; §3 now says
what a per-case standard's ledger is and that a venue MAY register a
seat's payout at creation from the value the seat published under its
`quoteHash`, the seat's own later call reverting as a second call, which
ERAVON's personal track does; §4 now names the book's read view as the
standard's to state and admits "the latest unexpired at the draw" among
the stateable choices. The seats' remaining findings are disagreements
between the venue documents and the law (a draw "from the roster as of
the filing block", a judge ruling "under standing orders as of the draw
block", one `withdraw` for parties and seats alike, a separate silence
function beside `advance`, residue paid to each seat's current holder
from inside the venue, prices in the chain's coin) and are the documents'
to fix; each seat's `-DOC.md` states the reading it took. Two limits of
the measure stand: the harness engages a one-member panel, so a draw is
never exercised as a choice, and it never tests the converse of §7.5
(a nonzero `quoteHash` where a quote was decoded); two seats covered both
in their own tests.

**Naming.** On the text as it now reads, §10 names the interface's
identity, the sha256 of `galeed-conformance/venue-replay/src/IGaleedVenue.sol`:
`0x8ba090aaae8784b8eb2603036f9f03b6414769acbd98fc4b8daed9c7ad4c2a6a`, named on 2026-09-16. The text itself at the naming has sha256
`0x0765a30f34d2f3c70ca51a77b2e65d014ebdd7b0dc34467629eddb6e10665f4d`. The identity named on 2026-09-09
(`0x53e8be6a4b933d96ffef59f57cc62854c6f370fd525f55ea5388cf4bafccfa68`) is
superseded and stands here; no venue deployed for use bound to it.

## Textbook revision after the ERAVON cross-check (2026-09-17)

Two sentences read as absolute where the ERAVON standard and the Desk's
declared-view reading needed the boundary spelled out; neither states a
MUST and neither touches a member. §1 Vocabulary: "The desk reads none of
them on its own account; a view a judge's own standing orders name for the
desk to call and show generically is the judge's data and adds nothing to
the desk's vocabulary." §3 `withdraw`: "a venue MAY, outside this
interface, push a seat's claimable amount to the payout that seat
registered, and pays a seat nowhere else." The interface identity §10 names
is unchanged, `venue-digest.sh` recomputing
`0x8ba090aaae8784b8eb2603036f9f03b6414769acbd98fc4b8daed9c7ad4c2a6a` over
`IGaleedVenue.sol`; the text's own sha256 after this revision is
`5ad3b7d0ddb8978cda246252d49d17ec7599ec42fb241730e191b0ce934e35ca`.

## Textbook revision of 2026-10-14: the covenant

The English name of the `amanah` on the face of the text is **covenant**
(Covenant at the head of a sentence), where it was standing orders; the
spec token `amanah` and every member name are as they were, and the
Chinese 判法 is untouched. In `galeed.venue/1` nine passages (two in the opening, two in §1, §2.3's `amanahHash` row, §2.4's heading and body, one each in §2.7 and §4) changed, every one a
noun phrase and none a predicate; the article and the verb follow the
singular ("the covenant names a bench", "the covenant's and the forum's").
The interface identity §10 names is unchanged: `venue-digest.sh` recomputes
`0x8ba090aaae8784b8eb2603036f9f03b6414769acbd98fc4b8daed9c7ad4c2a6a` over
`IGaleedVenue.sol` unchanged; no corpus input,
prediction or answer moved, the corpus vectors that carry the words
"standing orders" inside an entry body being sample bytes the law does
not read. The text's own sha256 after this revision is
`5eeb7e4bd4336511935aeac277e79ed1441c94ca5eba976c82e414dd3fa162e4`.

## Revision of 2026-10-16: the two words of a seat, and the fifth rejection

**Why the text moved after its naming.** The registry law of 2026-10-16
made the judge's document and the guild's covenant documents of the law,
and a named seat's word became the `entry_id` of the covenant entry the
judge's document offers while a drawn seat's word stays the `sha256` of the
guild's text, which every member carries as an `amanah` entry of its own
ledger. The judge ruled that the MUST clauses of §4 and the words of §2.4
be revised in place under §10's allowance, before any venue deployed for
use bound to the identity, and the naming redone on 2026-10-16 by the same
act with the interface file unchanged. What changed: §2.4 names the two
words and how a desk resolves each; §2.5 reads a drawn seat's quote from the
guild's covenant (`galeed/1` §6.2's `quotes`, `galeed.roster/1` §5.10);
§2.9 names the one form of `galeed/1` §9.1 and says neither boundary of
§9.3 is visible from inside a call; §4's `engage` MUST reject two words
that differ, the fifth rejection, `rosterHash` being the roster document's
`word`; §5, §7 items 3 and 15 and §8 step 3 follow; §10 records the
revision and the redone naming. The ABI, the `Seat` struct and the twelve
functions are as they were, so the identity of `IGaleedVenue.sol`,
`0x8ba090aaae8784b8eb2603036f9f03b6414769acbd98fc4b8daed9c7ad4c2a6a`,
is unchanged, recomputed by `venue-digest.sh`.

**The review.** The ecosystem reader of the five-law review measured the
identity, diffed the interface file against §1 (the declaration verbatim
after a license line, a pragma and one comment line, which §10 now says),
checked §2.4's two words against `galeed.roster/1` §3a.3, §3b.3 and §7,
and found the replay never sent two members with differing words; the
replay (`VenueReplay.sol`) now asserts the fifth rejection for every
drawing venue and its reference venue passes. The law reader's items were
prose: §2.5's parenthetical, §2.9's "first topic" (topic 1 of `galeed/1`
§9.1), §7 item 3's "the covenant entry the judge's document offers", and
§10's account of the redone naming; all folded. In round 2 the readers found §2.9's counting sentence still in
its round-0 form, and the fold set it (a reader whose basis admits the
venue among its registries and lists the judge's key in `senders` counts
it where `galeed/1` §9.3 does); the Status says that §10 lets the naming be
redone until a venue deployed for use binds to the identity; §7 item 2 says
"first indexed topic"; the header rule names the blank line the reference
venue carries; the replay suite gained a drawing reference venue with the
fifth rejection's two tests and the equal-words success, and its build
products left git (Court fbf1cd5f). In round 3 the ecosystem reader found
the drawing reference venue drawing from a panel any sender had recorded
under the terms, against §4; it now records panels under `(msg.sender,
termsHash)` and draws from the guild a case names, the replay engages a
stranger's panel under the same terms and asserts the guild's member is
still drawn, and a panel book with a book-branch venue completes §7 item
15's three branches, so that every assertion of the replay runs in the
harness's own tree; §2.9's final clause, read as a guarantee over every
basis, was narrowed to a judgment whose bytes pass `galeed/1` §4.3 under a
key of the lineage, in the ledger under every such basis where §9.3 counts
its record (Court f9fbca9b). In round 4 the ecosystem reader showed the replay's
stranger step caught only a venue drawing the latest panel by anyone, and
the replay now records the stranger's panel before the guild's first as
well, so that a venue drawing the first panel by anyone seats the
stranger's member and fails; the three reference venues pass, and a
first-by-anyone probe venue fails (Court 0efa3d8b). The text's own
sha256 after the revision is `5d2bcee0c3d41b243867730a5d272853896bf5f1ff0dbb85605383eb810893cf`.


## Revision of 2026-10-23: the current key, the frozen panel, the router

**Why the text moved after its naming.** The judge ruled on 2026-10-22 and 2026-10-23 that moving a key and moving to
a later ledger law are routine acts the desk completes in one step, that a
key stolen after it was moved can do no harm anywhere, and that the laws
guard against outside attackers and set no mechanism against an operator's
own mistakes or a guild's internal affairs. The five laws were amended in
place during the development period by the judge's itemised draft of 194
changes (2026-10-23), each existing passage drawn from the base by script
and occurring once in it; the cores move with them and are named again by
the same acts, the superseded digests standing here.

**What changed.** §1's interface gains `successionBook()` and `routeGas()`,
`setPayout(key, payout)` and `withdraw(token, key, payout)` name the key,
`engage` takes a `router`, and the same file declares `IGaleedSuccessionBook`
(`current`, `root`), the `RouteView` struct, and `IGaleedRouter` (`route`):
seventeen members. `accept`, `rule`, `resign` (§2.7, §2.9), `setPayout`,
`withdraw` (§3), and `engage` (§4) accept only the current key of the
address they act for, read from the book at the call; the address recorded
stays the one seated or engaged. §3 drops the registration of a payout at
case creation; `withdraw` registers a payout on its first call that names
one. §4 records panels under the root of the sender's record, with the
router and its code hash, and freezes into a case, at its creation, the
guild's root and the panel it draws from; a router named by the panel is
called by `staticcall` with exactly `routeGas()` gas at every draw, and a
code hash that differs, a call that fails, and an index outside the members
or naming a member seated or offered each leave the case with no usable
panel. §7 and §8 follow, §8 gaining step 13 (the judge moves its key) and
step 14 (routers and the frozen panel).

### Round 0: the checkpoint

The judge's revised text was taken whole and rewrapped; §10 returned to its
unnamed form, the naming to be redone under its allowance, no venue having
deployed for use. Two things were made explicit where the draft left them
open. The draft's interface file and §1 carried three member lines with
doubled indentation (an artefact of the replacement); the file and §1 now
indent every member alike, and the candidate identity is the sha256 of that
file. §4 and §7 item 15 freeze "the latest panel recorded under the guild's
root and the terms before the creation block, where that panel is
unexpired at the creation": the latest panel decides, and a latest panel
that has expired leaves the case with no usable panel rather than reviving
an older one, so that a guild that removed a member by a later panel never
sees the removed member return when that panel expires. The replay
(`venue-replay/`) was rewritten against the revised interface: it deploys
the succession book of `galeed.roster/1` §4 (the core's contract, copied
byte for byte) before the venue, registers payouts from the key's current
key, moves the judge's key on the book in step 13 and acts on two seats
opened before the move, engages panels with fixed, first-eligible,
reverting, gas-spending, and replaced routers in step 14, opens a case in
the block a panel is recorded, draws again after an offer expires once a
later panel is recorded, and moves the guild's key; the three reference
venues read the book, record and freeze panels by root, call the router as
§4 states, and draw again from the frozen panel; the three suites pass.
`galeed-core/contracts` gains `GaleedSuccessionBook` (913 runtime bytes,
codeHash `0xdb3293b42187b8b7270e62d5eaafee45af02c9caf3a0c8fe376cb4195f2f6aca`)
and the standard router `GaleedRouter` (3304 runtime bytes, codeHash
`0x6afd223e4e082b00713cac171c8c79eeba716480bd563f82354ee1e648364aa2`, one
code for every rule table, the table kept as the code of a data contract
the constructor creates), with their suites: 60 tests including the book's
replay invariants. The registry is unchanged (codeHash
`0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443`).

### Round 1: twenty seats, then the fold

Reader B and the four audit seats found nothing in the succession book, the
standard router, or the registry, and every finding above informational
against the replay: it checked the acting key at one point in a seat's life
and on an account whose payout was already set (FUZZ medium, VULN medium,
ADV and SEC low), measured the frozen panel only where the latest one was
unexpired, under one terms, for a guild named by its root (FUZZ low), and
never measured the exact router gas or the pre-check (FUZZ, VULN, ADV low);
SEC added that it neither checked the venue's book against the family's
code nor opened a case before any payout was registered. The audit gate
therefore starts at round 2.

The text folds. §4 freezes, as the judge's text reads, the latest of the
panels recorded under the guild's root and the terms before the creation
block that are unexpired at it, round 0's narrower reading being withdrawn:
a latest panel that expired leaves an older unexpired one to serve, the
guild's own choice of expiry being the guild's affair. A router's return
data is exactly one word, an index naming a member seated or offered on the
case leaves no usable panel, and a transaction that cannot give the call
`routeGas()` reverts whole as a MUST (reader A's F4, B's F10). §7.15 states
§4's two panels, §7.16 has `successionBook()` name a book of
`galeed.roster/1` §1, §7.17 has the documentation state the terms a venue
reads panels under, its draw rule without a router, and who can choose its
seed, and §10 counts the functions of `IGaleedVenue`. §8 steps 2, 3, 13 and
14 describe the replay as rewritten. With them the judge's draft of the
venue's outcome views (VO1 to VO20) is applied whole: `Seat` gains
`standbyCredited` and `rulingCredited`, the interface the `Outcome` struct,
`partyRoles()`, `outcomeOf` and `advanceOf`, twenty members in all, with
§2.12, §7 item 18 and §8 step 15; the interface file, regenerated from §1,
has the sha256 the judge's draft gives,
`0xf97ad599d9d4f5149fb93962c15f18b2f601251f2085358c3117ad8fe5af391e`.

The replay was rewritten against these. Before every call §1 gates by the
current key it moves the record to a fresh key and sends the call from the
key current a moment earlier, through a contract, carrying code, and from a
contract's constructor at the current key's address, each refused, before
the current key's own; it keeps its own record of the panels it engaged and
predicts the frozen panel and the member of every creation and redraw; it
sweeps gas limits over a creation and an advance under a router that
answers by the gas it receives; it reads `outcomeOf` and `advanceOf` around
every ruling and advance and checks the credited fields and the claimable
against them, and at its end that no credited field fell and that the
judge's payout and claimable equal its seatings' credited fields. The
reference venues escrow the amount and the fee, credit a standby half and a
ruling half, hold the parties' shares outside the economic face, and report
`buyer,seller`. Of fifty mutants of the reference venues, each breaking one
MUST, the replay catches forty-seven; the three it passes are a book held
in a settable variable (§1 Identification and the declared codeHash carry
it), an `outcomeOf` without its own range test whose arithmetic reverts for
every rejected rung (equivalent), and an `outcomeOf` that answers on a ruled
seat for other rungs (the MAY of §2.12). The standard router draws a rule
over the panel's members among the places of `members` in linear time
(48 million gas for 400 members became 520 thousand), returning the place
it lands on; `CODEHASH.md` records its new codeHash
(`0x4f1e03d2aa8039addc8a19c076f273434cd96db80a17f56e31529785b2f335dc`,
3349 bytes), the cost per member, that the codeHash attests the runtime and
not how the table was written, that a draw is as unpredictable as its seed,
and that a delegated account is no router; the router keeps its table in a
data contract and no immutable, the reasoned departure from the item's
letter that every table share one codeHash. The book's address is declared
per chain by the family, mainnet's being the reference.

### Round 2: twenty seats on the folded text, then the fold

Reader A found the venue's outcome views applied as the judge's draft
writes them and the interface file at the draft's sha256. Reader B and the
four audit seats found nothing above informational in the succession book,
the registry, the reference venues' behaviour, or the standard router's
draws; everything above informational was against the replay or the
router's table. Reader B planted twenty-eight mutants of the new MUSTs that
the replay did not catch. SEC found a gated call refused only from the key
current a moment earlier, never from the root or a key between, the book's
code checked only for a drawing venue, and, on a chain before Cancun, a
router carrying the standard code hash over a table whose first byte
executes, which anyone could destroy (low each). VULN and ADV found every
redraw measure on the offer path alone and step 10's idle advances not held
to `advanceOf` (low each); FUZZ and ADV found the shares measured for shape
only (low). Round 2 does not count toward the audit gate.

The router. `rules()` and `route` revert (`ForeignTable`) where the code of
the table's address is empty or does not begin with STOP, so that the table
this code reads can execute nothing on any fork. The new code hash is
`0x492e67518544e136c69897b93df1555ccf722f438fbb5bbd3d00f9a1f6348986` (3,496
bytes); `CODEHASH.md` takes the constructor's checks as the list of tables a
desk refuses, states the constructor's fork floor (`MCOPY`, Cancun), and
gives the cost per judge seated.

The text. §2.9: a key the ledger has retired, which the book may still
name, is accepted and anchors nothing. §2.12: the role words are distinct;
the shares together are no more than `amount`, summing to it where every
rung splits the whole among the roles; the dispute `outcomeOf` takes as
made is in the form the venue's documentation names; `advanceOf` reports
what `advance` does by the named seat's own clock, and once the seat has
left flight what the call does on the venue's other clocks is outside the
`Outcome` and its binding, the seat's credited fields counting it. §4:
`RouteView` carries the parties as `seatOf` reports them. §5: the role words
are spelled as §2.12 states. §7: item 2 has `seatOf` revert for a pair never
seated; item 15 states §4's face on the venue and on the book, the router
and its code hash recorded, the book taking only a current key and naming
the venue's succession book and route gas; item 16 has `successionBook()`
fixed by the code; item 17 adds the form of the acceptance and the dispute
`outcomeOf` takes as made; item 18 adds the revert for a pair never seated,
`ruled` in every `outcomeOf`, and a ruling fee only from a ruling the seat
gave. §8 steps 1, 3, 4, 6 to 9a, 11, 13, 14 and 15 describe the replay as
rewritten.

The replay. Step 1 checks the book's code for every venue and reads
`successionBook()` and `routeGas()` from the venue's code placed at another
address. Step 3 engages `[J]` last, so that every draw rule seats `J`. Step
13 moves each record twice before its first gated call and refuses the call
from every key the record held before. Step 14 gives every panel a word of
its own, adds a router that writes state, one over a panel listing a member
twice, and one whose index hashes the view's case, terms, token, amount,
rungs and parties, places each gas sweep by the path's own cost and
requires it to land, and runs one redraw suite per redraw path the venue
has, after an expired offer and after a lapse: the frozen panel after its
expiry and over a later panel, the router call swept, a seated member, an
index outside `members`, a failing router, a router whose code changed after
the creation, and the root a case froze after the named address joined
another record. Step 15 measures every ruling and advance it sends: the
shares within the amount, an advance's ruling fee zero, each rung ruled on
a snapshot, the predictions before acceptance against the disputed seat
where the amount, the range and the time are unchanged, `outcomeOf` on the
accepted, disputed, past-window and expired seats, `advanceOf` zero at a
window's last second and on every seat that left flight, the claimable
counting what the transaction adds to the judge's other seatings, and,
through two optional hooks, what each role receives against its share; at
the end every judge's credits are counted, every `Seated` names the seat's
judge once per pair, a seat that gave no ruling carries no ruling fee, and
no party's money is claimable through the economic face. Three reference
venues are added for the branches the first three do not take: one that
redraws after a lapse, one with no ladder and the ruling in `extra`, and
one whose dispute narrows the range; the reference venues now draw before
they write a seat's new state. All six suites pass.

A test seat ported the 135 mutants of round 2's seats and of the fold onto
the rewritten replay and references: 131 are killed. Of the four survivors,
`outcome_ruled_any` is lawful under §2.12's MAY, and the other three are one
edit, a report of who bears the ruling fee that differs from what the
venue's code does. No read of the interface or of the token can see it: the
fee was escrowed before any `Outcome` existed, and a fee refunded to the
party that paid it lies outside the `Outcome`, so the binding of
`rulingFeeFrom` rests on the venue's code and the replay reads it for shape,
as its README says. A comparison of the predictions over the rungs two
ranges share was weighed and not taken, since a venue's rules may make what
a rung pays depend on the range a claim narrows.

### Round 3: ten seats on the folded text, then the fold

None of the four audit seats found anything, at any level, in the contracts
the laws freeze: the succession book, the registry and the standard router.
ADV ran the views front-run and back-run on both redraw paths over three
venues and four routers; SEC measured the router's STOP guard on five forks,
Paris to Osaka, a forged table beginning with STOP, an empty table, a table
at the wrong nonce and a destroyed one; VULN compared the router with its
previous code over 160,000 views; FUZZ ran two stateful campaigns of 51,200
calls each and tried the guard on all 256 first bytes. Under the gate the
judge set on 2026-10-17 (`docs/eravon-standard-v1-audit.md` §二), which
counts the contracts and holds findings against the replay, the reference
venues, the text and client rules informational, folded as they come, this
is the first of the two rounds the gate requires. The seats' findings were
all against the replay: redraws measured only on the paths the suite's hooks
named and the gas probe's margin (ADV, FUZZ); the book the replay moves keys
on not required to be the book the venue names, `successionBook()` and
`routeGas()` read without a check on storage, the view at a redraw
unmeasured, and an `engage` through a contract (SEC); the moved key's
ruling, the hooks taken as switches, and the redrawn seats never ruled
(VULN, FUZZ). Reader B planted nineteen mutants of MUST boundaries the
replay did not catch and three lawful venues it refused, and found two
reference venues' defects: a zero word seated, and a lapse redraw of a case
carrying consent opening an offer.

The text. §1 has `successionBook()` name the book the family declares for
the deployment's chain (`galeed.roster/1` §9). §2.3 states `rungMin` for a
ladder of either order, and a ruling or resignation inside the window comes
from the seated judge's current key. §2.7 lets the venue take a consent
field of the guild's covenant quote as the member's word. §2.8 makes the
commit window a condition: a commitment MUST be accepted at every moment,
from the case's existence on, at which no seat has yet existed or some seat
is in flight, so that a redraw after every seat left flight opens it again.
§2.9 accepts, and anchors nothing for, a key the book names that the ledger
has retired or its lineage does not hold. §2.10 accepts `resign` only while
the seat is in flight. §2.12 narrows what lies outside the `Outcome` to what
an `advance` does on the venue's other clocks to other seats, and to this
one where the call finds it out of flight; `advanceOf` reads the window
`seatOf` reports; on a seat in flight an `advance` credits on that seat only
what its own clock makes due; and the binding holds on the state the
accepted call finds. §4 reverts the call, with every effect it had, where
the router call cannot be given `routeGas()`, and where a draw finds no
usable panel the venue seats nobody at that step, a creation refused and a
redraw opening no seat. §7 items 6, 9, 10, 15, 16, 17 and 18 follow, item 17
adding the moment the venue records a `caseId` and what becomes of a case
with no usable panel, item 18 the two shape bounds. §8 is rewritten to say
what the merged replay does. The interface file is unchanged (sha256
`0xf97ad599d9d4f5149fb93962c15f18b2f601251f2085358c3117ad8fe5af391e`).
`CODEHASH.md` states the table bound as the encoding with its STOP byte (the
largest accepted encoding 24,544 bytes) and has a guild measure `route` on
the router it names.

The replay merges the five seats' patches. Redraws are found by observation:
on each path by which a call takes a seat out of flight (an expired offer or
a lapse under `advance`, the judge's decline or resignation, an `advance`
naming a seat that left flight while a later seat's clock has run out, that
seat an offer, an accepted seat or a disputed one), the replay sends the
call and, where a `Seated` follows, runs the whole set of redraw measures on
that path; the suite's hooks are statements it checks; every seat a redraw
opens takes a commitment and is ruled on snapshots at its first sixteen
rungs; the view at a redraw is read by the echoing router and by one that
hashes the case's fields; and over the whole replay every `Seated` of a
drawn case carries the frozen panel's word and a member no earlier seat
holds. The gas probe calibrates its own entry, and the sweep finds the
lowest limit at which the call lands and tries every limit from 50 below it
to 400 above. Step 1 requires the book the venue names to be the replay's
own, with a hook for a book at a constant address, and reads
`successionBook()` and `routeGas()` under state-diff recording, on the
venue, every venue of its standard and the panel book. Commitments are sent
on the offer, through a contract, in a dispute and on every redrawn seat;
every exit from flight keeps the window, `accepted` and range; every clock
is tried at its last second; step 9b resigns a disputed seat at `windowEnd`;
step 7 rules rung 7 where `rungs` is zero and refuses an `extra` with a bit
outside its type; step 13 measures the moved key's ruling as every ruling
and has a contract the guild's key calls engage; receipts are counted from
`Transfer` logs; the role words are distinct; no judge but `J` has a payout.
Two optional hooks join: `quoteOf` (the seat freezes the quote's
`keccak256`) and `ladderDetermined` (a seating whose ladder waits for a
claim). The reference venues refuse a zero word at creation and carry the
copied consent to a redrawn seat, and their documentation states the
`caseId` derivation, the moment it is recorded, the state mapping, what
becomes of a case with no usable panel, and who can steer the seed.
`foundry.toml` raises `gas_limit` and `memory_limit`. All six suites pass.

A test seat ported the mutants of rounds 2 and 3, 241 of them, and 19 lawful
controls onto the merged replay and references. The merged replay left
fifteen unkilled, and two of them were gaps of the replay. First, at a small
`routeGas()`, a venue that calls the router short and finishes the path of a
draw that finds no member passed, since the gas probe never fails when short
and that band lay below the sweep; a router that answers only under exactly
`routeGas()` and reverts at once otherwise now has its own sweep from 50
below the least limit at which a redraw whose router fails lands to 400
above (six mutants). Second, a venue that hands the router all its gas never
ended under the raised `gas_limit`, the spending router burning whatever it
was given; that router now reverts at once when handed more than
`routeGas()` (one mutant). With both, every mutant is killed but eight:
`outcome_ruled_any` and an idle advance crediting the judge's previous
seating, lawful under §2.12; three reports of who bears the ruling fee,
unobservable through the interface and the token; and three changes of the
fee `outcomeOf` reports before acceptance on the venue whose dispute narrows
the range, which only the comparison not taken below would see. All 19
controls pass, and eight lawful venues under suites that declare a hook
falsely, or leave one out, are refused at the hook's assertion, as the
replay intends. A drawing suite now spends about 3.1 billion gas.

The comparison of the predictions over the rungs two ranges share, proposed
a third time (VULN, FUZZ), is not taken: a venue's rules may make what a
rung pays depend on the range a claim leaves open, and `outcomeOf` reports
against the range `seatOf` reports at the time it is read.

### Round 4: six seats on the folded text, the fold, and two readings of the fold

None of the four audit seats found anything above informational in the
contracts the laws freeze: the succession book, the registry, the standard
router and the interface file, the three codeHashes recomputed from a clean
build by every seat. ADV ran the views front-run and back-run on ten paths
over six venues and five routers (3,933 runs), a griefer's gas at every
redraw, the book under 41,784 orders of adversarial declarations and
accessions in one block, and a moved key at every state; SEC walked the
stolen-old-key table over the book, the registry and the venues, with a
thief holding every key any record left over 96,000 stateful calls, and the
router's guard on five forks under Foundry and anvil; VULN compared the
router with its previous code and a model of `CODEHASH.md` over 300,000
views and checked the book against a model of records over 10,000 sequences;
FUZZ ran 371,339 book calls against §4.2, 76,128 and 96,000 router views
against a model, and 320,000 stateful calls on the six references with zero
violations. With round 3, this is the second consecutive round with nothing
above informational in the contracts, which closes the audit gate the judge
set on 2026-10-17. Everything the seats found was in the replay, the
reference venues' documentation, `CODEHASH.md`'s cost note, or the text.

The text. Reader A found that round 3's fold of §2.10 had made the exit a
restriction only; §2.10 now has the venue accept a resignation that meets
the three conditions and hashes, on a seat in flight, at every moment up to
`windowEnd`, a revert §4 requires of a draw apart, refuse every other call,
and take or refuse one past a nonzero `windowEnd` by its own rules (reader B
the same). Where §2–§7 and the replay disagreed on a point the replay has
measured since the freeze and every reference venue keeps, the text takes
the replay's rule (reader B): §2.6, a disputed seat MUST run the ruling
window; §2.7, an open offer's `accept` MUST NOT be refused for time up to
`windowEnd` and MUST be refused past it; §4, every draw, by a router or by
the venue's own rule, seats only a member neither seated nor offered on the
case, compared by address, and each member's share of a standby split is
credited on account of that member's seating. §2.12 closes what lies outside
the `Outcome` to sums going back to whoever put them in or to the party
whose sum the venue held, every other sum to a role counting in its share
(SEC), and has both views answer by their arguments, the chain's state and
the block's timestamp and number alone, whoever calls them (SEC). §2.8's
window holds the case's end (reader A); §4 has `routeGas()` fixed by the
code (reader A), `RouteView.seated` list one entry per seat in order, the
router's code hash checked, and the seat a redraw follows leave flight as
the call that ends it requires (reader B); §2.3, §2.5, §2.7, §2.11 and §2.2
are worded to match. §7 follows, item 16 stating the property (a constant or
an immutable) where it stated a proxy for it (SEC), item 17 adding the
moment a seatless case ends and what of the `caseId` a party can choose,
item 18 the share and caller lines; §10 counts a venue as one that also
meets every line of §7, and Status and §10 make a change to a line of §7
`galeed.venue/2`. §8 is rewritten for the replay below. A reader seat read
the fold's diff and found the rules it added in indicative prose, which §10
does not bind, a contradiction in §2.3, the accept cutoff half carried, and
§8 claims the replay does not make; all were folded, and its second reading
found one line of §7 in the same error, folded with its wording. The
interface file is unchanged (sha256
`0xf97ad599d9d4f5149fb93962c15f18b2f601251f2085358c3117ad8fe5af391e`).
`CODEHASH.md` gives the cost of `route` as a band with its upper bound, the
first touch of the table's account and what the sender of a drawing call can
lower, and has `WEIGHTED` draw by the same seed as `UNIFORM` (ADV, reader
B).

The replay merges four seats' patches. Every path that takes a seat out of
flight is observed twice, under the frozen panel and after it expired under
a later panel, and again on the seat a redraw opened, the judge's
resignation of a disputed seat among the paths (VULN); every redrawn seat
refuses a stranger and a contract and anchors each ruling (VULN); the view a
venue hands a router is read from the call and every field but the seed
compared (VULN); the logs of a call the replay expects refused are
discarded, since forge 1.8.3 records a reverted frame's logs, and receipts
are read from what the token records (VULN, FUZZ); `successionBook()` and
`routeGas()` touch no storage, balance or code and answer alike once
balances, the clock and the block move, and the views answer alike from
every caller (SEC); the ruling seat is ruled at 64 rungs and the range
tested below as above (reader B). A log a venue emits in an inner frame it
reverts inside a call that stands stays beyond the replay, as its README
says; failing on every reverted frame would refuse lawful venues. The
reference venues document the acceptance and the dispute `outcomeOf` takes
as made, the terms bytes, who steers the seed and the `caseId`, and that no
case exists without a seat. A drawing suite spends about 6.2 billion gas.

A test seat ported every venue mutant of rounds 2 to 4, 294 of them, and 27
lawful controls onto the merged replay: 283 are killed and every control
passes. Of the eleven alive, two are lawful (`outcome_ruled_any`, and an
idle advance crediting the judge's earlier seating on another clock), four
are unobservable through the interface and the token (three reports of who
bears the ruling fee, and a ruling that pays a role a sum from other cases'
escrow beyond its share, which §2.12 now makes unlawful), three are the
narrowed comparison not taken, and two are the reverted-frame logs above. A
measure of the books at the end of the replay would see the hidden payment
and also refuses the lawful idle credit; it is recorded with the seat's diff
and becomes the replay's only under a rule that what a venue credits or pays
comes out of what it holds.

### The naming

§10 names the interface's identity, the sha256 of
`galeed-conformance/venue-replay/src/IGaleedVenue.sol`,
`0xf97ad599d9d4f5149fb93962c15f18b2f601251f2085358c3117ad8fe5af391e`, named
on 2026-10-24 on the text as it now reads, which has sha256
`0xd48adddf6f48d3f6fbf5553e51aa1efe37b40f9aadb521d402fbf880f7734767`. No
venue deployed for use bound to the identity named before
(`0x8ba090aaae8784b8eb2603036f9f03b6414769acbd98fc4b8daed9c7ad4c2a6a`, named
on 2026-09-16 and named again on 2026-10-16), which is superseded and stands
here.

### The solvency rule, and the naming redone

After the naming the judge was shown what each choice entails for the hidden
payment the replay could not see and ruled, on 2026-10-24, that a venue pays
out of what it holds. §3 now has the tokens a venue holds, after every
action it accepts, cover in each token everything claimable through the
economic face once it has wound down: every seat then in flight, and every
seat the wind-down opens, ended by its judge's resignation or, past its
window, under `advance`, every case with no seat in flight ended as its
documentation states, and every party having taken what the venue holds for
it; a credit or a sum moved to a role that only another case's money or no
money covers breaks the rule. §7 item 14 carries the same line, and §8 step
15 states the measure. The replay measures the venue's books after each rung
of the first ruling seat, after each ruling of a seat a redraw opened, and
at the end of the replay: it ends every seat in flight, and the seats those
endings open, by its judge's resignation or, past its window, under
`advance`, has every party collect through the suite's hooks, and requires
each venue it met to hold, in the fee token and the harness token, what
every judge it seated there can claim. Its code is the code the test seat
measured beside its full rerun, comments apart: of the 294 mutants the
hidden payment and the seat's two probes of the same class are killed, the
idle advance that credits a judge's earlier seating with no tokens behind
it, lawful until this ruling, is now a mutant and killed, and the 27 lawful
controls pass. A drawing suite spends about 7.3 billion gas. A reader seat
read the fold and had the rule stated as the wind-down test itself rather
than as where each sum comes from, the wind-down fixed (the seats it opens
included, each seat ended one way, the seatless case ended as documented),
§7 item 14 per token, and §8 and the README claim only what the replay
measures (the two tokens, sixteen rounds, collection through the hooks, step
12 counted before the closing sweep). Holdings are the venue's own balance,
judged at action boundaries.

The interface file is unchanged, so §10's identity stands; the naming is
redone on this text by the same act, and the text now has sha256
`0xbd92682d74a4b467cbf4814def6ba12ba7f746d0f21f2bfeb8193bf1ded481bf`. The
text named earlier the same day
(`0xd48adddf6f48d3f6fbf5553e51aa1efe37b40f9aadb521d402fbf880f7734767`) is
superseded and stands here.

The judge confirmed on 2026-10-24 the rules round 4 wrote as MUST where the
text took the replay's rule (the ruling clock of a disputed seat, the window
and the cutoff of `accept`, the guarantee of `resign`, every draw's
eligibility, the standby share on the member's own seating, the closed class
outside the `Outcome`, views that answer alike whoever calls, every line of
§7 binding).
