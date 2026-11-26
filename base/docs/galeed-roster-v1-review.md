# galeed.roster/1: the review record

The convergence of `galeed.roster/1` (docs/galeed-roster-v1.md) is run the
way `galeed/1` and `galeed.papers/1` were run: adversarial readers of the
text and independent implementations written from the text and the
harness alone, one round at a time, every finding folded in one pass, the
criterion, the harness, and the corpus following, until the readers report
nothing open and the implementations reach zero divergences with every
closed boundary witnessed on both sides. The law replaces the prose
predecessor `galeed-guild-rosters.md` and the product's own reading in
`crates/galeed-roster` (NOTES.md), which the request of 2026-09-14 asked
to be frozen by a criterion.

## Round 1: three implementations, two readers, one corpus auditor

Implementations: Rust, Node.js, and a second Python, each written from the
text and HARNESS-ROSTER.md with the criterion run only as a black box.
All three reached zero divergences on the 219-case corpus at seeds 1 to 4
on their first comparison run, and beyond the corpus (Rust 26,890 fuzz
inputs and 133 hand-built edges, Node 11,276, Python 10,000 and 47) found
no disagreement. Readers: one adversarial reading of the text against the
settled laws, the design documents, the product's NOTES, the commissioning
request, the five product anchors and the prose predecessor (21 findings);
one audit of the corpus and the harness against the law's boundary list
(38 unwitnessed sides, 45 hand re-derived predictions with no
disagreement, 11 harness findings). The implementations reported 58 text
findings between them, mostly the same dozen places.

Folded (commit after this record): the logs set is drawn from the
addresses the caller declares as registries, a contract that lets a caller
name another address in the `judge` topic being no registry (§1, §9);
`galeed/1` §9.1's citation replaced by §11's; §2.1 step 2 rewritten so
that `%` always opens an escape and steps 1 and 2 are decided on octets;
`E_JSON` stated to cover a readable non-object; extension members: what
they say is untested, what they are is the reader's, and a guild that
writes one outside the reader's universe takes its roster off every reader
(§2.2); the succession record gained an optional `reason` token
(`E_SUCCESSION_REASON`), restating `galeed/1` §6.6's examples so that a
seat's two rails carry one word and resolution reads neither (§4, §9);
`name`, `terms` and a verifier's `name` are strings of unrestricted scalar
values, and producers publish `galeed/1` §3.4's canonical bytes with none
of §3.3 or §3.5 applied (§3.1, §7); the `bench` row split into sentences and
the asymmetry between judges and verifier elements stated (§3.4); an `int`
row fails only on a non-number, and the multi-test tokens state no order
(§3.2); §5.1 reads standing at the address given, §5.4 at the final
address, both stated; §5.3's guard order stated in prose, a ring of eight
stopping `E_CYCLE`, and the duplicated attempts of a revisited address
shown to reach no answer; §5.4 step 4 carries any decoding token and
refuses a succession record of any `from` or chain; step 7's rows carry no
attempts; step 8 gained verifier rows carrying `name` and `protocols`, the
bench being their finals and trails; step 9's `guild` is `G`; §5.5 names no
token and a caller without a trusted `now` hands the door `unresolved`
without calling it; §5.6 dedups over both halves, reads `deny` against
judges rows alone, and names a pointer's chain mismatch `E_POINTER_CHAIN`;
§6.1's refusals name a chain id at or above 2^53; §7 gained the consuming
tool's gate (re-resolve at the act, refuse an address the fresh set lacks)
and named the guild tool's refusals one by one; §9 gained "which registries
a reader scans", "what a guild's listing follows", "the registry carries
other kinds" (a family law reads the latest publication of its own kind),
and the contract-account display rule; §10.4 no longer attributes the
reader to `galeed/1`, and §1 restates `galeed/1` §3.4 item 5 over UTF-8
bytes for keys above U+FFFF. HARNESS-ROSTER: every file member present and
in form, `null` never the absent member, the `B` absent half unreachable,
`publication` follows no record, `decode`'s bench shows element objects,
`resolve-guild` gained `verifiers`, `candidates`' stopped guild spelled.
The corpus grew from 219 to 276 cases, every unwitnessed side the auditor
named now witnessed (§3.2 and §4.2 order pairs, the ring of eight, two
statuses in one block, a cycling address with a false status, attempts
across hops, pointer pieces, the chain id's bound, document-order judges,
protocols as written, escaped names, non-ASCII and astral keys, the
pass-through range's ends, every argument count, no command and an unknown
command), and the README carries the boundary list §10.1 makes a
precondition.

Two decisions the fold made against a product or design reading, recorded
for the judge: retirement is the latest status and is resumable (the
design's invariant 7 and ARCHITECTURE K4 said "终局"; `setStatus` is a
toggle and the design's own §六.1.3 builds resume), and a listed judge or
verifier whose own record stops is a stopped row and never a refusal of
the guild (the product's crate propagated the error; one cycling address
would otherwise take every other member off every candidate list). Both
go to the design documents when the law freezes, with invariant 23's
担保随迁法 restated as a guild's own act (the roster rail follows every
binding record; not migrating a guarantee is executed by republishing
without the address), invariant 8's "不参与判定" narrowed to a member's
meaning, and the panel path's closed exclusion table gaining a fourth
name for a stopped member.

Between rounds the judge's supplement of 2026-09-14 (`guildTerms`) was
folded: an optional roster member `{version, sha256, uri?, quotes?}` that
offers the guild's judges as a pool under one standing-orders text and
per-venue quotes (§3.1, `E_ROSTER_GUILDTERMS` in §3.2, §3.3, §3.4), the
pool form's obligations in §7 (the guild engages every member with
`guildTerms.sha256` as the word, every member carries the text in its own
ledger, a client refuses to sign without the text and the venue's quote),
`guildTerms` in the guild answer (`null` where absent) and in `decode`'s
roster, 26 corpus cases (302 in all). The supplement's venue key
`<chainId>:<codeHash>:<token>` is read with `<token>` as the settlement
token's hex20, the instance of one code settling in whatever token its
deployer chose; the judge may correct that reading before the freeze.

## Round 2: the readers on the revised text

The two readers re-read the text with the supplement. Roster reader: 15 of
21 settled, 6 partly, 11 new (two that changed an answer: §1 and §5.5
disagreed about a caller without a trusted `now` on a self-maintained
bench list, and the pool form's word contradicted `galeed.venue/1` §2.4's
account of `amanahHash`). Folded: the clockless client's rule moved to §7
as an obligation, only the pointer row of §5.5 reading `now`; `galeed.venue/1`
§2.4's first sentence now names the pool word beside the registered one
(prose only, no member and no MUST, noted in that law's record); the venue
key carries an optional settlement-token segment on both forms and a reader
takes the keyed quote where it exists; a drawn pool seat's quote is the
guild's and its `quoteHash` the guild's bytes' `keccak256`; "byte-equal" is
scalar value for scalar value with the digest over the decoded value's
UTF-8; the §3.4 writer alone produces roster bytes and `galeed/1` §3.5's
acceptance test refuses a lawful roster; a guild engages no empty pool;
`guildTerms` named in the guild tool's refusals; a verifier object's and a
`guildTerms` object's extension members reach no answer; §5.4 step 4 says
only a non-binding record reaches it; the `<token>` wording and the chain
id's bound in the row. The fold made the law stricter in one place since
round 1: a succession record's `reason` of another form was an extension
member and now fails `E_SUCCESSION_REASON`; no document is deployed, so
nothing is stranded. Design edits the reader added to the freeze list:
ARCHITECTURE K4's constraint line (`bench` shape is a decoding fault),
design §6.1.4 and G3 rendering a version that decodes to nothing, §6.6 and
§五.5 reading the latest publication of the judge kind, the pre-engage
check accepting a pool entry that is not the member's current version,
§五.5's quote reconciliation against the guild's quote for a pool seat,
contract 1 naming the §3.4 writer, FAMILY-LITERALS' `galeed:guild:` prefix
and re-pointed sources, the product's case normalization, G6 reading
`reason` beside the ledger `kind`, invariant 41 gaining the two-rail
check, and the v-panel-engage anchor's pool branch.

Round 2's implementations and the corpus auditor run on this text.

## Round 3: the reader's confirmation pass

The roster reader re-read the round-2 fold: 9 of 11 settled, 2 partly, 4
new, none changing an answer. Folded: one deployment can be named by both
key forms, so §7's pool form now fixes the lookup, the first key present of
`<chainId>:<address>:<token>`, `<chainId>:<address>`,
`<chainId>:<codeHash>:<token>`, `<chainId>:<codeHash>`, and the client's
refusal reads on that lookup; the lookup left §3.4, which keeps the two
keys' meaning, so that §7 is again the one `[O]` section; `galeed.venue/1`
§2.5's parenthetical, which said nobody could copy a quote for a drawn
seat, now says a pool's quote can be copied in advance and a judge's own
cannot (prose only, no member and no MUST, noted in that law's record);
the `sha256` row names the UTF-8 encoding of the pool text as what the
digest is over, as §7's member-side clause already did; §5.4 step 4's
parenthetical reads "a record that binds nobody". The reader's own answer
to the symmetric token segment: complete on the axis it was raised for,
the residue being the precedence M1 closed.

## Round 2: the implementations, the corpus auditor, and the freeze

The three implementations, updated from the revised text alone, reached
zero divergences on the 303-case corpus at seeds 1 to 4 on their first
comparison run at every revision of the round, and beyond it (Rust 26,912
fuzz inputs and 376 hand-built edges, Node 14,657 across three probes,
Python 10,000 and 132) found no disagreement. The corpus auditor verified
the README's 39 rows, re-derived 45 predictions with no disagreement, and
named three unwitnessed sides and three README defects. The
implementations reported 27 text findings between them, none changing an
answer. Folded: the venue key row states its split rule (two or three
segments, the second's length telling the items apart, the third a hex20
alone), that the key's chain id is compared to nothing, and that the quote
spelling is lowercase in both halves against its either-case neighbours;
the `sha256` row names its preimage against `protocols`' and tests the
hex32 form alone; §3.4 says no nested object's extension member reaches an
answer; §4.2's `reason` row names the token form in full; §5.4 step 9 says
why `guildTerms` is the one member always present; §7 says a republishing
tool works from the document bytes and that a quote of zero bytes is a
quote present; §8 glosses the two chain tokens; §10.1 names two more sides
the corpus cannot witness. The corpus grew to 306 (an escape with
uppercase digits, a `reason` above U+007E, a guild answer whose
`guildTerms` carries the two required members alone), the README's three
defects were corrected, and the digest scripts guard against a missing law
text. On the grown corpus the three implementations' round-2 artifacts ran
again at seeds 1 to 4: zero divergences, zero prediction differences.

## Freeze

On that state §10.5 names the core's release digest,
`0x640861a0b110bcb4e39bbba5a855ac5c567b5be38c48d431a8d098c01ed91f1d`,
computed by `criterion-digest-roster.sh` over `gro.py`, `grolaw.py` and
the `galeed/1` core digest, named on 2026-09-14. The design changes the
rounds recorded went into the Desk documents in the same commit;
`galeed-guild-rosters.md` is superseded and says so.

## Textbook revision after the ERAVON cross-check (2026-09-17)

The 2026-09-16 recast re-pinned this law's core to the recast `galeed/1`
core; §10.5 names `0x8cd984a17c7bbf211edb0417dcdac674bd07f5745daef1cd60691e52d30ed275`,
recorded in `galeed-v1-review.md` Round 12, and `criterion-digest-roster.sh`
recomputes it unchanged today. One sentence is added to §7 after the
four-form key rule: a venue standard's own document may narrow the four
forms for its venues (a standard with no declared address has no address
form; one that prices by settlement token may require the token form), the
narrowing being the standard's to publish, and a client reading such a
standard refuses what the narrowing refuses. The four-form rule and the
least a client refuses are as they were; ERAVON's venue document is the
first such narrowing. The text's own sha256 after this revision is
`504ceff88636aedbf73bdbc3b34d4b6f4af6a4f6b77790738fbaad3199661897`.

## Textbook revision of 2026-10-14: the covenant

The English name of the `amanah` on the face of the text is **covenant**
(Covenant at the head of a sentence), where it was standing orders; the
spec token `amanah` and every member name are as they were, and the
Chinese 判法 is untouched. In `galeed.roster/1` twelve passages (§3.1's `guildTerms` row, three in §3.4, two in §5.5, one in §7 and five in §9) changed, every one a
noun phrase and none a predicate; the article and the verb follow the
singular ("the covenant names a bench", "the covenant's and the forum's").
The core §10.5 names is unchanged: `criterion-digest-roster.sh` recomputes
`0x8cd984a17c7bbf211edb0417dcdac674bd07f5745daef1cd60691e52d30ed275` over
`roster-py/` and the `galeed/1` core unchanged in every byte; no corpus input,
prediction or answer moved, the corpus vectors that carry the words
"standing orders" inside an entry body being sample bytes the law does
not read. The text's own sha256 after this revision is
`3c611b8a15cbff18f9859b5e69fd5953782651cc6ade22d69c931a4a98991fee`.

## Revision of 2026-10-16: the registry law and the two documents

**Why the text moved after its naming.** The judge's card and the guild's
rulebook were the two documents of the family that lived outside every law:
a judge's document was a shape two tools wrote and read differently, and a
guild's pool text was a member of the roster that carried a digest and a
URI, so a client read a copy or nothing. The judge ruled on 2026-10-16 that
both become documents of this law, that the roster point at nothing off the
chain, and that the law be amended in place and the core re-named by the
same act of §10.5, the superseded digest standing here. What changed: the
title is "GALEED registry law v1" and the registry publishes whole
documents through `publish(bytes)`, `Published(address indexed publisher,
bytes32 indexed word, bytes document)` with `word` the `keccak256` of the
bytes, and `StatusChanged(address indexed who, bool active)`; a publication
is `(emitter, blockNumber, logIndex, document, word)` and §2.1 decodes it
in four steps (`E_HASH`, `E_JSON`, `E_KIND`, the kinds); §1 defines the
reserved prefixes, "of a kind" (a publication failing step 1, 2 or 3 is of
every kind, so bytes nobody can read never let an older document stand in
for them) and `candidateOf`; §3a is the judge document `galeed.judge/1`
(`judge`, `issued`, `amanah.entry_id`, `ledger.root` and `ledger.basis`,
the optional `name`, `home`, `note_md`; tokens `E_JUDGE_*`); §3b is the
guild covenant `galeed.guildamanah/1` (`guild`, `chainId`, `issued`,
`version`, `text_md`, the optional `venues` and `quotes`; tokens
`E_GUILDAMANAH_*`), the roster's `guildTerms` gone; §5.3 walks sixty-four
hops; §5.4 steps 3, 4 and 9 read the kind, refuse another version, and
carry the covenant member; §5.7 `judgeOf`, §5.8 `resolveJudge`, §5.9
`covenantOf` and §5.10 `quoteOf` (the five keys, one function for a
judge's and a pool's quotes) are new; §7 publishes, and a named seat
freezes the `entry_id` the judge's document offers while a drawn seat
freezes the `sha256` of the guild's text; §8 lists the tokens; §9 says the
registry carries every kind. `HARNESS-ROSTER.md` follows with ten commands.

**Round 1.** Three implementations written from the text and the harness
alone (Rust with `sha2` and `sha3`, writing the reader, the canonical form
and the basis rules itself; Node.js with `@noble/hashes`; Python with
pycryptodome's Keccak) each measured zero divergences on the 430-case
corpus at seeds 1 to 6 on their first run and zero disagreements beyond it
(Rust 33,695 inputs, Node.js 41,268, Python 40,054, lines and rings of
sixty-two to sixty-six hops among them). The readers' and implementers'
findings, none a divergence: §3.2 and §4.2 cited "§2.1 step 6" where the
section has four steps; `resolveJudge(a, now)` read no `now`; §5.10 called
a venue key two or three segments and then tried a one-segment key; §10.1
claimed `quotes` agrees under either order while §3b.1 tests none of its
members (two implementations measured the UTF-8 order of astral and BMP
keys); §5.4 step 9 said `null` where the guild published none, while a
guild whose unreadable bytes precede its roster has a covenant candidate
that stops; §1's "of a later version" covered strings that name no version;
§3a.1 named the embedded core's test without saying how a basis alone is
fed to it; §5.2's list omitted two kinds; §5.3's reason for the duplicated
attempts was false of `E_TOO_DEEP`; §4.3 and §7 carried no sixty-four. Folded:
`resolveJudge(a)` and the harness line of three arguments; "of another
version, a later version among them"; the short kind names mapped to their
prefixes; `msg.sender`; §2.2 says a member carried whole (`quotes`,
`ledger.basis`) is carried as that value; §3a.1 names the basis rules and
the embedded core's way to them (an audit input of any root with that basis
and an empty anchor set answers `NO_LABEL` exactly when the basis fails
them); §5.4 step 9 says `null` where `covenantOf` finds no candidate; §5.9
names `D`; §5.10 has five spellings and `Q` empty without `quotes`; §7's
sixty-four, the quote hash zero where a venue decodes none, the client's
refusal bounded to a venue that reads a quote. The corpus grew from 430 to
491 cases: the covenant with both mismatches, the `quotes` object with
U+FF01, U+FFFF and U+1F600 keys and nested names, `{"kind":5}` as every
kind's candidate, unreadable bytes and a wrong word before a roster, the
bare prefix, the prefix without its slash and a trailing space as kinds,
the judge document's basis at each of §9.4's edges on both sides, the
`reason` token at both edges, the reader's UTF-8 and surrogate faults, a
roster at block and log index 2^53 − 1. The README's boundary list names
its witnesses by slug and note. Court f3d8c631.

**Round 2.** The three implementations' round-1 builds showed the nine
divergences the dropped `now` of `resolveJudge` makes (the eight
three-argument answers, and a fourth argument now misuse), and zero after
the one adjustment on seeds 1 to 6 (2,946 comparisons each), with zero
disagreements beyond the corpus (33,801; 37,593; 40,086 probes). Wording
folded: §5.8 decides from `a`, `L`, and `chain`, and the §5 preamble lists
`now` where a predicate reads it; §3a.1 spells the basis rules out and
tests them on any hex20 root; §2.2 says why the whole-value members are
carried whole (`quotes`, whose row reads none of its members;
`ledger.basis`, whose row reads all of them and admits no others) and that
a `venues` element is carried with its three members alone; §1 names the
law whose literal `galeed.verifier/1` is; §5.4 says "another version";
§5.7 carries the decoded document as §2.2 carries it; §5.10's second
segment is "where present"; §7's refusals are stated over walks (an address
some walk reaches as its final address with a trail of sixty-four); §10.1
lists the guild answer's parts in full and names the compared surface;
§10.4 names `keccak256` and `sha256` and the §9.4 basis rules §3a.1 names.
The corpus grew to 493 (a nested window refused; equal windows on two
chains lawful); the harness contract says a fourth `resolve-judge` argument
is misuse. Court fbf1cd5f.

**Round 3.** The three implementations ran their round-2 builds unchanged
with zero divergences on seeds 1 to 6 (2,958 comparisons each) and zero
disagreements beyond the corpus (9,301; 15,038; 10,595 probes). Every seat
read §3a.1's spelled-out basis rules as narrower than `galeed/1` §9.4
(three members named where a `chains` object has five; the class item's
`codeHash` given no form; the arrays unsaid), the criterion following §9.4;
the parenthetical now names the five members, the arrays and the hex32
form. §5.7's heading returned to its own line. The harness contract names
`keccak256` and `sha256` and carries the independence sentence the three
family contracts share. The corpus grew to 500 with seven refused basis
forms (a class `codeHash` short, upper-case, hex20 or an int; `registries`
and `senders` that are not arrays; a `senders` element outside hex20).
Court f9fbca9b.

**Round 4.** The three implementations ran their builds unchanged with
zero divergences on seeds 1 to 6 (3,000 comparisons each) and zero
disagreements beyond the corpus (1,812; 2,382; 2,595 probes); the seven
refused basis forms agree in every program. §3a.1's parenthetical, read as
closing "exactly" over three names, now reads "exactly the five members
`chainId`, `fromBlock`, `toBlock` (ints, `fromBlock` ≤ `toBlock`),
`registries`, and `senders` (arrays)". Court 0efa3d8b; the law reader read
the sentence once more and found it one way; the texts were named.

**Naming.** §10.4 names the `galeed/1` core `0x58b621c37880c60ff88380c6a90c16f6eeb18a24fc31949bd31796ee770e4a0d` and §10.5 names the
registry core's release digest

    0xd668449c05a55b5900ab8dc96b1b9e5d0b52a9970ce0e50aabb54ccbb08aa3cd

computed by `criterion-digest-roster.sh` over `gro.py`, `grolaw.py` and
that line, named on 2026-10-16; the digest named on 2026-09-16
(`0x8cd984a17c7bbf211edb0417dcdac674bd07f5745daef1cd60691e52d30ed275`)
is superseded and stands here. The text's own sha256 at the naming is
`8969497f8fc0be018b00c9a3e6d194c41b225ff5bcdf0d1b56b7d1c17ebd5ab5`.


## Revision of 2026-10-23: the succession book and the guild card

**Why the text moved after its naming.** The judge ruled on 2026-10-22 and 2026-10-23 that moving a key and moving to
a later ledger law are routine acts the desk completes in one step, that a
key stolen after it was moved can do no harm anywhere, and that the laws
guard against outside attackers and set no mechanism against an operator's
own mistakes or a guild's internal affairs. The five laws were amended in
place during the development period by the judge's itemised draft of 194
changes (2026-10-23), each existing passage drawn from the base by script
and occurring once in it; the cores move with them and are named again by
the same acts, the superseded digests standing here.

**What changed.** The succession record (`galeed.succession/1`) and its
sixty-four-hop walk are gone, and with them `E_CYCLE`, `E_TOO_DEEP`, and the
six succession tokens: §4 is the succession book, a contract whose
`Declared` and `Acceded` logs a reader replays (§4.2: a declaration binds
from the current key to a key that has not entered the book, replacing any
pending one; an accession counts from the pending key of a current holder
that has not entered; a key that has entered is never named again), and
§5.2 `currentAt`, §5.3 `resolveIdentity` (the final key, the trail from the
address asked, the attempts) read it. §3c adds the guild card
(`galeed.guildcard/1`: `guild`, `issued`, and the judge document's three
optional members), §5.11 `guildCardOf`, and the guild answer's `card`
member; the roster loses `expires`, `name`, and `terms`, which a roster
that writes them carries beyond its table, and §5.4 its expiry step, the
steps after it moving up by one; `now` is gone from every predicate, the
guild answer carrying the roster's `issued` as written in place of an age.
§3a.3 binds a seat only to a document whose `judge` was the current key at
its position and has not retired in the ledger it points at; §7 and §9 say
how a key moves on the book and the ledger alike. `HARNESS-ROSTER.md`
follows: the logs file carries `declarations` and `accessions`; the kind
words are `roster`, `guildcard`, `judge`, `guildamanah`, `verifier`;
`guild-card` is a new command; `resolve-guild`, `bench`, and `candidates`
lose their `<now>`; no answer carries a stop.

### Round 0: the checkpoint

The judge's revised text was taken whole and rewrapped; §10.4 and §10.5
returned to their unnamed form. One phrase was made explicit where the
core had to choose: §5.3's attempts are listed "in the order of §4.2's
walk", by `(blockNumber, logIndex)` across the keys of the record. The core
moved in both files: `grolaw.py` replays the book (`Book`), answers
`currentAt` and `resolveIdentity` from it, decodes the card, reads
`guildCardOf`, drops the three roster members, the succession table, the
walk and `now`; `gro.py` reads the four arrays of the logs file and serves
`guild-card`. The generator was rewritten for the book: 552 cases (the
decode tables with the card's and the roster's members beyond the table;
the replay's every rule on both sides, the walk's order, a long record of
sixty-five hops, attempts in walk order across keys; the card in every
guild answer and through `guild-card`; the four-array logs file in every
misuse form), the criterion agreeing with every prediction of seed 1. The
README's boundary list was rewritten to the revised sections.

### Round 1: twenty seats, then the fold

The three `gro` implementations agreed with the criterion and every
prediction on all six seeds (552 cases each) and over 53,888, 59,110 and
22,842 probe inputs; no divergence. Reader A measured that the bench of §5.4
step 7 and §5.5 and the `deny` of §5.6 reached only forward from the listed
address, contradicting §5.6's own sentence and papers §1: a guild that
relisted a moved verifier under its new key dropped the old key from the
bench, and a party's `deny` of a judge's old key lapsed. The fold reads both
by the whole record. §5.3 defines a record's **keys** (its root, then each
key in the order it acceded); the bench is every key of each listed
verifier's record, the keys before the listed address included; `deny`
suppresses a judges row whose record holds a denied key; the criterion's
`grolaw.py` gains `record_keys` and reads both by it. Under every other
input the answers are the round-0 ones; the one corpus prediction the rule
changes is `list_mid_record`. `HARNESS-ROSTER.md` gains `gro current-at`
(§5.2), which no surface measured (the Rust and Python seats' D7). The
prose folds: §3a.3 names a seat from a document only where its `judge` has
no retirement in an audit of the ledger it points at; §3b.3 and §3c.3 read
the last publication of the kind as `candidateOf` reads it; §4.1 says the
accession's `root` is data; §4.2 says the replay is total and relative to
the book the reader declared; §4.3 and §5.3 drop the walk; §5.3 counts every
declaration of a key of the record, whether or not it bound and whenever it
was sent; §5.8 reads no chain; §7's key tool accedes the holder it moves
from and reads `current(holder)` after (SEC's I5); §7 separates the member
drawn, the router's or the venue's, from the redraw, the venue's alone;
§9 names the panel book and the book a reader declares for each chain
(SEC's I4), and dates the ledger's retirement as §7.4 does. The corpus grows
to 605 cases: `current-at` at every position class, `deny` and the bench by
record (a key before the listed address, the final key, two rows of one
record), a record rooted at the zero address, two holders naming one key, a
non-binding declaration that keeps the pending key, the book's boundaries
reader D found witnessed by cases that do not show them, a moved guild's card
and covenant, a judge's status at the origin and at the final key, a kind
that is no string before a roster, and the logs file's position pairs
within and across all four arrays; the README's §4 table now witnesses the
two current-key conditions jointly, since each implies the other, and lists
the holder's cleared pending key as one-sided. The review's earlier sentence
that no answer carries a stop means that no identity resolution stops; a
guild answer's `covenant` member carries §5.9's stop.

### Round 2: twenty seats on the folded text, then the fold

The three `gro` implementations, run unchanged from round 1 over the folded
text, diverged from the criterion on fifteen cases of every seed, all of
them the fold's two changes: the seven `current-at` cases, a command none
of them had, and eight cases of the bench and `deny` read by the whole
record. Each implementer brought its program up to the text and the
harness, after which all three agreed with the criterion and with every
prediction on all six seeds (605 cases each) and over 80,161, 58,612 and
30,816 probe inputs. The programs changed, so this law's closing round is
round 3.

The fold. §1's book admits a call, from any sender a transaction can
carry, exactly where §4.2 binds or counts (reader A). §5.2 names a position
as a pair in §4.2's order, `blockNumber` first, that no record need hold,
reads `a`'s record as the replay up to the position has it, and says that
`current(a)` reads a record at the greatest position, which every
`currentAt` leaves unread (the Node and Rust seats, reader D). §5.3 has an
accession take up the declaration that last made its key pending (the Rust
seat), and the keys before `a` begin the root's trail (the Python seat).
§5.6 counts a row whose record is the guild's own as a row like any other,
each address once (the Node seat). §7's judge document names an `amanah`
entry of the ledger (`galeed/1` §8.1) and §9 has the ledger retire the
ceding key at the earliest block time and count none of its later records
(reader A). §10.1's compared surface is every answer of every command the
harness contract compares, a current key at a position among them (reader
A, the Python seat), and §10.4 writes the digest on a line of its own in
backticks (reader E). `HARNESS-ROSTER.md` orders the positions of
`current-at` as §4.2 does.

The corpus grows to 640 cases: `current-at` with `blockNumber` compared
first both ways, the records later in the position's block, a
declaration's own position, a record at the position asked near the top of
the range and every record below the greatest position, a holder whose
pending key took up another holder's record, and every misuse spelling of
the two new arguments, the address and the logs path (readers D and E, the
Node and Rust seats); a final key's pending key, which is no key of its
record, through `resolve-identity`, the bench and `deny` (reader D, the
Python seat); the root of a listed final key; a key that acceded after the
roster; a replaced declaration's target; two declarations naming one key; the
zero address as a judge's root; and a guild that lists its own root and is
denied its current key (the Node and Rust seats). Three notes still in the
round-0 sense of the bench are rewritten, and the README's current-key row
keeps its one joint witness (reader D).

### Round 3: ten seats on the folded text, then the fold

The three `gro` implementations, run unchanged from round 2 over the folded
text, agreed with the criterion and with every prediction on all six seeds
(640 cases each) and over 65,081, 39,079 and 101,589 probe inputs of their
own; none of them changed a byte. Round 3 is therefore this law's closing
round, and after the fold below they agreed again on the grown corpus
through the manifest-driven comparator (658 cases on each of six seeds, each
run exiting 0 with no divergence and no disagreement). Reader D's 96 mutants
of the criterion left 16 alive on every seed: three the README already
explains, three equivalent, and ten that marked boundaries the corpus did
not witness, each killed by a probe of D's.

The fold changed prose alone; the criterion is unchanged. §4.2's accession
bullet says that the accession, setting `holder`'s pending key to none,
takes up the last declaration of `holder` that bound, the one that made the
`emitter` `holder`'s pending key, and §5.3's `attempts` excludes the
declarations a counting accession took up (§4.2), the declaration `final`
has pending included among the attempts (reader A, the three implementers,
reader D). Round 2's sentence there had read the take-up as the declaration
that last made the key pending anywhere; the criterion, and cases 0294 and
0295, read `holder`'s own.

The corpus grows to 658 cases (readers D, the three implementers): a logs
file with a declaration at `(2^53 − 1, 2^53 − 2)` and its accession at the
greatest position, read by `resolve-identity`, by `current-at` at that
position for either key, and by the bench, so that the record every
`currentAt` leaves unread and `current` reads is witnessed on both sides;
`candidates` over a guild with no `deny`, its own row contributing its final
key; a verifier object whose `addr` is absent, uppercase or an integer
(`E_ROSTER_BENCH`), and a venues element whose `chainId` is absent or a
string (`E_GUILDAMANAH_VENUES`); a publication without `document`, a status
that is no object or whose `blockNumber` is absent or a string, and a logs
file whose root is an array (misuse); and `current-at` positions spelled
`+3`, `3.0` and `0x3` (misuse). The README's §5.2 row names the record at
the greatest position, the §5.3 row cites b020, b021, b023 and q006, b022's
slug moves to the list side, and the note of 0612 says that every record
below the greatest position is read. `bcov.py roster` measures the
criterion's branch arms over its corpus, and `BOUNDARY-AUDIT.md` carries its
row: seed 1, 658 cases, 509 arms, the seven not both-sided the main guard,
the sixteen-mebibyte bound and the unused helpers. Reader D's 96 mutants,
rerun over the grown corpus, leave six alive on every seed, the three the
README explains and the three equivalent ones; the other 90, the ten that
marked the gaps among them, are killed on every seed.

`compare-roster.py` takes the manifest as the corpus: every corpus path a
case names must carry a file, except the two paths the generator lists as
`absent`, which must carry none; a corpus with no case and an unreadable
manifest are disagreements; it prints the first sixty disagreements and
exits 1 where it found any.

### Round 4: the fold read again, then the fold

Reader A read this law whole on the round-3 fold and found both folded
passages right and agreeing with the criterion, the corpus and a probe of
its own: a holder that declares one key twice, a stranger naming the same
key between, the key acceding, and a late declaration of the holder, where
the accession takes up the second declaration and the replaced one, the
stranger's and the late one stay attempts. The corpus killed the stranger's
reading but not one that takes up the first binding declaration, so the
probe enters the corpus as the logs set `redeclared_twice` with its two
`resolve-identity` cases (660 cases). The audit seat SEC found a chain where
a record never moved, which a guild may list it on: §7 now has a key's tool
move its record on the book of every chain the family declares a book for,
whether or not the record has left anything there. §9 says that the family
declares, where it registers its literals (§8), for each chain the book its
readers resolve identities on there, which venue §1 and §7 item 16 cite
(reader A). §4.2's last sentence holds for a reader whose logs set holds
every record of the book before the record it finds (rust-gro's round-3
doubt, reader A). A reader seat checked the fold's diff twice and restored
the word "finds" there. The criterion is unchanged; the three `gro`
implementations, run unchanged, agree with it and with every prediction on
the 660 cases of six seeds, each run exiting 0.

### The naming

§10.4 names the `galeed/1` core
`0xbff37a5daa94411829ccb8849f2f9db4b66815a9c4d7dce7710998038b4322d9`, and
§10.5 the release digest of the `galeed.roster/1` core,
`0x16930747d34be16244ccd19e459738ffb0034046911d6139b2a44c2e8cd63c5c`, named
on 2026-10-24 on the text as it now reads, which has sha256
`0x80c1f518bc1f10fcd542f3845b6bfd754a6d95f6db510bd5c24585ca4592b97d`. The
digest named on 2026-10-16
(`0xd668449c05a55b5900ab8dc96b1b9e5d0b52a9970ce0e50aabb54ccbb08aa3cd`) is
superseded and stands here.

## Revision of 2026-10-30: the second of the handing off

**Why the text moved after its naming.** `galeed/1` §7.4 was amended in
place on 2026-10-30 by the judge's itemised draft (the record of that law,
same section): a key has retired, besides at every record later than its
retirement, at a record of its retirement's own second that carries a byte
string passing §4.3, signed by the key, at a `seq` greater than its retiring
seq. The `galeed/1` core moved with it, so the digest §10.4 embeds moves and
§10.5 is named again by the same act, the superseded digest standing here.
This law's own text is unchanged but for §10.4 and §10.5, which returned to
their unnamed forms.

### Round 0: the checkpoint

The registry core moves by no byte of its own and reads no predicate of
§7.4; its corpus is unchanged (660 cases) and `compare-roster.py` agrees
with every prediction of seed 1. Seeds 2 to 6, regenerated in scratch trees
on the same generators, agree with the criterion on every case of the four
corpora (674 to 676 audit cases at each seed beside the 3656 canon, 54 sign
and 15 misuse cases; 692 papers, 241 evidence and 660 registry cases at each
seed).


### Round 1: six seats, then the fold

Reader A found one sentence of this text stating the rule of 2026-10-24 and
no longer complete: the two-rails paragraph's "counts none of its records
later than that" now reads "counts none of its records at which it has
retired, those later than that among them". The corpus is unchanged (660
cases), and the three `gro` implementations, unchanged, agreed with the
criterion on every case of six seeds. Seeds 2 to 6, regenerated on the
folded generators, agree with the criteria on every case of the four corpora
(706 to 708 audit cases at each seed beside the 3,656 canon, 54 signing and
15 misuse cases; 693 papers, 242 evidence and 660 registry cases at each
seed). The three seats' programs, run unchanged over the folded corpora,
agreed with the criterion and with every prediction on seeds 1 to 6; the
fold moved no answer of the criterion, so round 1 is this text's closing
round, closing with the parent's.


### The naming

§10.4 names the `galeed/1` core
`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d`, and
§10.5 the release digest of the `galeed.roster/1` core,
`0x9d0ce54d8b74ca3e97f3e2e5c22200f4eea2b2c3143c6770bee9d453320963d0`, named
on 2026-10-30 on the text as it now reads, which has sha256
`0x339c47df0cc09d5167b63bf33ea11a728dd6c0a140695953c6eb2c072e25f7fa`. The
two files of `roster-py` are byte for byte those named on 2026-10-24; the
digest moved with the `galeed/1` core digest it computes over. The three
`gro` implementations, unchanged since 2026-10-23, agreed with the core on
every case of six seeds before and after the fold. The digest named on
2026-10-24
(`0x16930747d34be16244ccd19e459738ffb0034046911d6139b2a44c2e8cd63c5c`) is
superseded and stands here.
