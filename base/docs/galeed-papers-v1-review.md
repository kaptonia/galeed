# galeed.papers/1: the review record

The convergence of `galeed.papers/1` (docs/galeed-papers-v1.md) is run the
way `galeed/1` and `zikaron.kit/1` were run: adversarial readers of the
text and independent implementations written from the text and the
harness alone, one round at a time, every finding folded in one pass,
the criterion, the harness, and the corpus following, until the readers
report nothing open and the implementations reach zero divergences with
every closed boundary witnessed on both sides. Fuzzing is deferred by the
judge's ruling and is recorded beside the digest when §13.5 names one.

## Round 1: seven readers and three implementations

Readers: documents and signing (A), payload and pairing (B), the door (C),
a paragraph-by-paragraph diff against the frozen twin (D), the corpus as
a third opinion (E), ecosystem fit against the desk design, the verifier
design, the roster law and the venue interface (F), the measuring
interface (G). Implementations: Rust, Node.js, and a second Python, each
embedding its own `galeed/1` core from the earlier convergence.

The three implementations reached zero divergences over the 192-case
corpus at once (Rust 8,765 further differential inputs, Node 463, Python
475 plus 22,800 fuzz runs), with one token-shape divergence in Python
over the index of a refusal record's `photos` fault. The readers found
100 items and the implementations 31; deduplicated, 34 classes. The
structural class was the door's fourth check, which five seats reached
independently: it compared the audited root to the note's signer, so a
seat that had rotated its key could never be acquitted; it convicted on
silence under any basis; it read no finding; and it answered two
questions with one state.

Folded (commit 60a23ac): the door rewritten on the twin's shape with six
checks (note, pass, clock, ledger, anchor, bench); lineage membership in
place of the root test; a covering basis, an unproven-bound record, and a
finding that names the dispatch each decided before any `FAIL`; the
result carrying `basis` and `bench`; the pass nullable; the bench
three-valued and succession-resolved; `PASS_EXPIRED` and `NOTE_EXPIRED`
split; the view stated over the parent's report (§9.0); refusal pairing
(§7.4); the report gaining `at`; the photo tokens split; the payload
tokens renamed; the parent's §6 preamble and subtree charset rule
imported; one paper-key definition with the producer rule. The harness
gained eager file reads, `pair-refusal`, and `--bench-unresolved`; the
corpus grew to 307 cases; `bcov.py` gained a papers mode and
`criterion-digest-papers.sh` was written. The desk design's papers
section was reduced to the desk's consumption of the law, and the roster
law named the `bench` member.

## Round 2: five readers and three implementations

Readers C, D, E, F, G on the revised text; the three implementations
updated from the text alone. Reader E's independent reading agreed with
the criterion and the generator on all 307 cases at seeds 1 to 4. The
three implementations each reached one divergence, the same one: the
`basis` echo when the note fails check 1, which the text conditioned on
the audit input and the criterion on the check. Beyond the corpus: Rust
about 31,000 inputs, Node 267, Python 267 plus 15,930 fuzz comparisons,
no other disagreement.

The readers found 61 items. Folded (this record's commit):

- Check 4 orders `BROKEN_LEDGER` first and convicts on `NOT_IN_LINEAGE`
  only under a `COMPLETE` label, a lineage being a function of the pile
  and a withheld succession the one absence a walk cannot see.
- Check 3 tests the note's deadline when no pass is in hand.
- Check 5 acquits nobody and convicts nobody on an empty ledger; a
  covering basis requires `fromBlock` 0; a dispatch is disputed only by an
  `AUTHORITY_MISMATCH` (a `SEQ_GAP` says nothing about the entry); the
  unreachable `EQUIVOCATION` arm is gone; the `PASS` arm names one entry
  that is both anchored and undisputed.
- §9.0 names the lineage as the parent's fixpoint, takes the unproven
  records from the report's own list, and closes the view.
- The result carries `root`; the four echoes are decided by the inputs
  and by no check; the bench array is bytewise ascending without repeats.
- §11 says what every value carries; §12's reach bullet says what a
  `FAIL` claims; §13.1 says what the seed varies; §13.5 names the digest
  recipe and records the fuzz deferral beside the digest.
- Harness: files are tested as well as read before any decision, an
  option takes a value only where its line spells one, the pass positional
  is present iff a token follows the note path, the size sentence carries
  the parent's words; `compare-papers.py` names its mode and compares
  canonical bytes; the digest recipe is the parent's.
- Corpus: 364 cases, with per-document witnesses of the parent's tokens,
  the orders' adjacencies, the empty record, the block range, two chains
  objects, a lineage key that signed nothing, a disputed dispatch beside a
  clean one, reachability across a missing entry, the bench three ways,
  and the misuse grammar clause by clause.
- Design, roster law, verifier design: every surface that supplies an
  audit input names its root; the note carries `seat` in `case`; the
  roster resolver returns the bench and names its three outcomes; the
  door page withholds the audit input on endpoint disagreement and renders
  `basis` and `root`; the self-check gate is split from the lateness lamp;
  refusal records issue on every refusal; the complaint machine takes the
  note the visitor showed; the family literal registry pairs the four
  document literals; the verifier design says six checks.

## Round 3: four readers and three implementations

Readers C (the door), E (the corpus as a third opinion), F (ecosystem
fit), G (the measuring interface) on the round-two text, and the three
implementations updated from the text alone. Reader E's independent
reading agreed with the criterion and the generator on all 364 cases
three ways. The three implementations reached zero divergences on the
corpus and beyond it: Rust six seeds and 32,964 differential inputs, Node
six seeds and 1,691, Python five seeds, 505 inputs and 31,050 fuzz
comparisons, no disagreement of any class.

The readers found two predicates still wrong and a body of stale prose.
Folded (this record's commit):

- Check 4 answers `UNKNOWN` with `NOT_IN_LINEAGE` under every label. A
  `COMPLETE` label says the pile in hand is whole; it says nothing about a
  succession the pile never held, and the parent's words apply: the pile
  has no basis. The convicting arm that the round-two text kept under
  `COMPLETE` convicted a successor on a truncated pile.
- A covering basis (§9.4) is decided per chain: on each `chainId` the
  objects are contiguous from block 0, every object names a registry and
  every lineage key; the round-two text tested the first object alone.
- §9.0 names the input's root and basis as members of the view, and the
  findings by the entry each names; §9.2 cites the parent's reachability
  by section; §10.3 says that a note that did not decode renders nothing
  and that a verdict is relative to root, basis, blocks and bench; §10.5
  is rewritten on the six checks; §12 says what a `FAIL` claims and
  gains the withdrawal and the no-basis bullets; §13.1 says every door
  result is compared as its whole canonical object; §13.5 names the
  parent's fuzzing by section and says what a change to a core file is.
- Harness: the audit input is the one named file whose fault the door
  answers in JSON (`LEDGER_INVALID`), every other unreadable or ill-formed
  file being misuse; `--bench-unresolved` takes no value, so a token after
  it is an argument beyond the list.
- Tooling: `compare-papers.py` derives a case's label once for the
  summary and the divergence groups; `criterion-digest-papers.sh` refuses
  to print over any `galeed/1` core but the one §13.4 names; the
  generator prints the §11 census, every literal of that section
  witnessed by a prediction (`PAYLOAD_OK` excepted by name, no interface
  spelling it).
- Corpus: 436 cases. Every consecutive pair of the pass, report and
  refusal orders that one document can fail both of, one two-fault
  document each, with the carried index where the order carries one; a
  bad pass that also names another note; a broken pass past the deadline;
  no pass at the deadline exactly; the bench read against the note's
  verifier and not the pass's; a chain in two contiguous windows, in two
  windows with a hole, and in two windows starting late; `toBlock` below
  the anchor; the second chains object short of `fromBlock` 0 and short of
  a lineage sender; senders that cover only as a union; a bare-transaction
  anchor passing and a bare transaction adding no coverage; a stranger's
  `UNPROVEN` record discarded by the trim; a stranger's record discarded
  beside a `GREEN`; a pile truncated to its genesis and a pile with its
  succession withheld, each answering `UNKNOWN`; a stranger's whole ledger
  under this judge's root; a lineage of three keys, covered and short;
  three dispatches of one note; `noteHash` as int, null, array and nested;
  the private key spelled `0X`, upper-case and bare upper-case; a value
  after `--bench-unresolved`; `--audit` and `--bench` repeated; one
  argument too many for `pass-check`, `qr-decode` and `pair`. Seeds 1 to 4
  clean; branch arms 374, every arm witnessed but the entry guard.

Two predicates changed after the implementations were measured (check
4's lineage arm and §9.4's per-chain rule), so no measurement stood on
the text as it then read, and a fourth round was run on it.

## Round 4: three implementations, no readers

Rust, Node.js and Python, each written anew from the two laws and the
two harness contracts alone (the earlier seats' code was gone with its
session), each embedding its own `galeed/1` core checked first against
the parent corpus (7,779 comparisons each, zero divergences), each
measuring over a private copy of the conformance tree.

| seat | seeds 1 to 6 | probes beyond the corpus | disagreements |
|---|---|---|---|
| Rust | 436 cases each, 0 divergences, 0 prediction disagreements | 19,784 | 0 |
| Node.js | 436 cases each, 0 divergences, 0 prediction disagreements | 6,364 | 0 |
| Python | 436 cases each, 0 divergences, 0 prediction disagreements | 12,669 | 0 |

No seat consulted the criterion's source to settle a case, since no
case diverged on its first measurement. Node's one self-correction
during the build (the `sign` command's preimage over a file carrying a
top-level `sig`) was settled by the harness sentence and agreed with the
criterion. The seats recorded the sentences they read one way before
measuring (the lineage fixpoint over accepted entries; an unproven
record naming a held entry; the empty ledger as the view's; the pass
positional bound to the slot after the note; §9.4's two scopes; §3.5's
one left-to-right parse; the repeat's index at the second occurrence;
the two readers of a surrogate pair); the criterion agreed with every
one, and none named a sentence that contradicts another.

One tooling defect surfaced: the generator's §11 census opened the law
by a fixed relative path, which a copied conformance tree lacks. The
census now finds the law on the corpus's ancestor path and says so when
it cannot; the corpus itself was never affected.

On this result §13.5 names the digest
`0x615e450e65513a2f12844484add6584e7247368a81bf1f3e9817dcd71c77d082`
under §13.1's fuzz deferral, the seats' 38,817 probes standing beside it.

## Textbook revision of 2026-09-24

With the ruling recorded beside `galeed/1` on the same day, three passages
moved, none stating a predicate: §3.2's sentence distinguishing the four
literals no longer compares them with the ZIKARON literals (the closed
list is as it was); §3's obligation on a verifier's key reads "it is never
the seat key of any ledger law, one key being the seat of one law"; and
the paragraph outside the grammar on a report's time and ledger relation
reads "a ledger the verifier keeps". The core is the one §13.5 names:
`criterion-digest-papers.sh` recomputes
`0x1bbbc141ffd2ced1d9a51d0d52dd2258519268375f7452167f7d93543b41f723` over
`papers-py/` and the `galeed/1` core unchanged; `compare-papers.py` over
the committed corpus at seed 1 reports zero disagreements with the
generator's predictions. The text's own sha256 after this revision is
`8a5c0e0b3d18e796e66fce576e8797bb580f120ca0e4b2da52f0e62ecd00e3fc`.

## Amendment of 2026-10-02: the service record (§7a)

The judge's amendment of 2026-10-02 added the verifier's service record,
`galeed.verifier/1`: the one document of this law that no key signs, published
from the verifier's paper key in the registry's calldata as a guild publishes a
roster, with its members (§7a.1), its order of decision (§7a.2), its reading
over a registry logs set (`serviceOf` and `serving`, §7a.3), its meaning
(§7a.4), the tokens and values §11 names for it, and §12's Subscription
paragraph; three harness verbs (`service-check`, `service-of`, `serving`) and
the logs file form of HARNESS-ROSTER.md joined HARNESS-PAPERS.md. §13.5
returned to its unnamed form for the review. The review ran the same way as
the law's own: three readers (law text; corpus and harness; ecosystem fit) and
three implementers (Rust, Node.js, Python) writing a complete `gpp` from the
law texts and the harness alone, measuring on six seeds and probing beyond the
corpus against the criterion run as a black box.

### Round 1: three readers and three implementations

Every implementation measured zero divergences and zero prediction
disagreements at every seed on its first run (529 cases per seed), and no
seat's §7a probes disagreed with the criterion (Rust 36,641 probes in all,
Python 19,451, Node.js 15,927). Two readings changed the criterion:

- **The reading inverted to fail closed.** §7a.3 as amended took as candidate
  the last publication that read to an object of this kind, so a latest
  publication failing `galeed.roster/1` §2.1's steps 1 to 4 was passed over and
  an older list read, against the section's own closing reason; and a later
  version `galeed.verifier/2` was passed over forever. The fold defines a
  publication **of another kind** (bytes reading, by steps 1 to 4, to an object
  whose decoded `kind` is a string outside the `galeed.verifier/` family), takes
  as candidate the last publication of `v` that is not of another kind, and
  decides it in order: steps 1 to 3 (`SERVICE_UNREAD` with `E_URI` or
  `E_HASH`), then §7a.2 over the bytes (the parent's §3 tokens reachable; a later
  version unread at `kind` with `E_KIND`), then `SERVICE_MISMATCH`, else
  `SERVICE`. Nine seed-1 predictions flipped and every token the reading can
  carry gained a witness.
- **The door's view over the pile the audit reads.** All three implementers
  found, independently and outside §7a, that §9.0 built the view's ledger and
  lineage from the supplied `pile` alone while the `galeed/1` core §13.4 names
  reads the pile joined with every carried `entry` (`galeed/1` §8.1, the carried
  registry form of the 2026-09-16 recast), so that a dispatch, a later entry, a
  succession or a genesis held only as carried bytes made the door fail or
  stall against its own report's anchored row (Rust 36,641 probes with that one
  class; Python 34 of 19,451; Node.js 85 of 15,927, every one gone under a
  supplied-pile switch). The fold reads §9.0 over the joined pile, the
  criterion builds it so, and eight door cases witness it.

Textbook folds: the preamble and the rule classes name the logs set and the
roster citation; the record is published from the paper key, the account-form
sentence being a guild's half only; the one-address consequence stated
exactly; succession not followed, statuses moving nothing, an empty `serves`
as the way out; `galeed.roster/1` §5.5's two rows; §13.1's compared surface
adds the service readings; §3.3 reads "every producer of a signed document"
and says the paper key's registry transaction is no message of its shape;
§2.1 says the readings yield a closed vocabulary or a `bool`; the first repeat
is "the least index whose element equals an earlier element" in §7.2 and
§7a.2; `kind` is tested on the decoded string. Harness and tooling: the three
harness files name the `galeed/1` core `0x75db…8a51`; `service-check`'s `sig`
sentence narrowed; `pair-refusal`'s `REFUSAL_INVALID` carries the index its
token carries; the transport hex spelling defined; the conformance README's
papers bullet in the unnamed form with the three verbs; the seeds 2 to 6 the
seats were first handed proved copies of seed 1 (the generator fails silently
in a copied tree without `../corpus`), so `compare-papers.py` now prints the
manifest's seed and digest first and the real seeds were regenerated beside
the generator's imports; the corpus grew from 529 to 577 cases (Court
c340b74c).

### Round 2: three readers and three implementations

Each implementation's round-1 build, unchanged, diverged on exactly 19 cases
per seed (the 18 service-of cases the inversion flipped and the pair-refusal
index), with zero prediction disagreements; each reached zero at all six seeds
by two changes, every one decided by a named sentence of §7a.3 or the harness,
and probed clean beyond the corpus (Rust 47,520 inputs, Python 21,557,
Node.js 22,224, zero disagreements). Nothing measured changed. The readers'
items were textbook and witnesses: the later-version parenthetical follows
§7a.2's order (a later version with another member set is unread at the
member set); the closing sentence of §7a.3 uses the defined term, limits "only
`v` publishes from `v`" to a registry of `galeed.roster/1` §1, and names its
refinement of `galeed.roster/1` §9; §7a.4's duration clause follows the
inverted reading; the record names a seat by an address of the seat's record
and one desk procedure replaces two (each element of `serves` resolved as
`galeed.roster/1` §5.5's array row resolves a bench element, the seat served
where that set meets the seat's own addresses); the guild consequence holds
where `galeed.roster/1` §5.4 reaches the address as final; §9.0 says the
carried entry joins "whatever that record's `sender` and `verdict`" and
scopes its closing sentence to `I`; the preamble cites `galeed.roster/1` §5.1;
§12's first bullet names the logs set, its Subscription paragraph cites the
seat's bench by both rows and drops the venue term from the company sentence;
the harness names the logs file's reader as `galeed.roster/1` §1's. The
corpus auditor found five misreadings the 577 cases could not catch (a lax
reader classifying another kind; canonical form classifying it; classifying
before step 3; walking back past another kind to a record that decides;
carried bytes taken only from lineage-sent records) and the corpus grew to
598 cases, each misreading now caught at seeds 1 and 2 (Court 72787ebc).

### Round 3: three readers and three implementations, the closing round

Each implementation's round-2 build, unchanged, measured zero divergences and
zero prediction disagreements at all six seeds of 598 cases, and the probes
on the round-2 witness classes found no disagreement (Rust 5,304 inputs,
Python 1,060, Node.js 5,136). The corpus auditor's own reading agreed with
the criterion and the predictions on every case at six seeds; 34 boundaries
and the `serving` arms are witnessed on both sides at every seed, every §11
literal is witnessed, and nothing on the compared surface is witnessed on one
side only. The law reader and the ecosystem reader found no contradiction
with `galeed.roster/1` or `galeed/1` and no sentence with two readings of a
measured answer; their items were prose in §7a.3's closing sentence and
§7a.4's desk procedure (the refinement names the later version too; the
parenthetical names every earlier test of §7a.2; a judge's matching keys are
those that signed for the seat, the note's `judge` and the `judge` of every
ledger entry, never a key the lineage holds that signed nothing; the note's
`judge` alone where no audit input is in hand; `serving` of one address is
the question where neither the seat nor any element of `serves` has moved),
folded with the naming and read by no predicate.

On this result §13.5 names the digest
`0xe377e2b87cd142a6e498faaf636a33e54c7a053860f48c0283b8cf03971eec89`
over the `galeed/1` core `0x75db…8a51`, under §13.1's fuzz deferral, the
seats' 174,820 probes across the three rounds standing beside it. The text's
own sha256 at the naming is `c6fa01e12409ef5770cd4ec3090b21e8abcc724fea4a18905e27c781b2f840d4`.

## Textbook revision of 2026-10-14: the covenant

The English name of the `amanah` on the face of the text is **covenant**
(Covenant at the head of a sentence), where it was standing orders; the
spec token `amanah` and every member name are as they were, and the
Chinese 判法 is untouched. In `galeed.papers/1` ten passages (one each in §1 and §4.3, three in §7 and five in §12) changed, every one a
noun phrase and none a predicate; the article and the verb follow the
singular ("the covenant names a bench", "the covenant's and the forum's").
The core §13.5 names is unchanged: `criterion-digest-papers.sh` recomputes
`0xe377e2b87cd142a6e498faaf636a33e54c7a053860f48c0283b8cf03971eec89` over
`papers-py/` and the `galeed/1` core unchanged in every byte; no corpus input,
prediction or answer moved, the corpus vectors that carry the words
"standing orders" inside an entry body being sample bytes the law does
not read. The text's own sha256 after this revision is
`bb41a161cd4fe413b8c92792e4d3e702c7fe213cf7a93a36b6765d1838d3757d`.

## Revision of 2026-10-16: the door reads the ledger as the audit decides it

**Why the text moved after its naming.** The door's view was built over
the pile the audit read, and the parent's revision of 2026-10-16 removed
the pile: the ledger is the carried entries a counted undiscarded record
carries, and the audit has two inputs. The judge ruled that this law be
amended in place with its parent and its core re-named by the same act of
§13.5, the superseded digest standing here. What changed: §1 says the audit
input has two inputs; §6.3 and §12 say covenant; §7a.3 reads the registry's
publication through `galeed.roster/1` §1's `candidateOf` and §2.1's four
steps (tokens `E_HASH`, `E_JSON`, `E_KIND`); §9.0 names the view (the ledger
as `galeed/1` §8.1 decides it, the lineage over every carried byte string
that §4.3 accepts, the findings, the anchored rows) and what §10 reads of
it; the former §9.3 (the anchored entry) is gone, covering is §9.2 and
disputed is §9.3; check 5 has four cases; the token `UNANCHORED` is gone;
§13.4 and §13.5 are in the unnamed form until the naming.
`HARNESS-PAPERS.md` follows in the logs set's publication form.

**Round 1.** Two implementations written from the text, the parent's cited
sections and the harness alone (Rust, 2,100 lines over `k256`, `hmac`,
`sha2` and `sha3`, calling the parent's `gl1 audit` as a black box and
computing the view itself; Node.js over `@noble/curves` and `@noble/hashes`)
each measured zero divergences on the 577-case corpus at seeds 1 to 6 and,
beyond it, two disagreements each in one argument-grammar probe (a first
token after `door` beginning `--`, which the criterion read as the note
path), adopted the criterion's reading, and found none afterwards (Rust
50,208 inputs with 6,040 view self-checks, Node.js 43,406, the door over
mutated audit inputs among them). Findings, none a divergence: §9.2
"Reachable" was read by nothing; §9.0 named view members no check reads and
left "over the accepted entries" undefined; §4.1's `verifier` row cited a
pairing that §5.2 does not hold; §8.2 step 4a's character class could be
read as a range; check 5's parenthetical named `VOID` where a `VOID` record
moves no label; §12's stray-anchor bullet spoke of bytes "never produced"
and its read-short bullet named check 4 for a case check 5 decides; §10.5
overstated the offline door; §1's bench said "froze" for a pointer; the
harness lacked "no command or an unknown command" and the first
positional's rule. Folded, all of it; §1 also says an array outside the
bench form is no bench and that the covenant the bench is read from is the
seated judge's own `amanah` entry. The corpus grew from 577 to 593 cases:
the note path and an option value beginning `--`, the bare `--` as misuse,
a registries array of class items alone, the stray counted anchor beside a
carried dispatch, a `PASS` under label `UNPROVEN`, the basis omitting the
sitting key while the carried succession admits it, successions failing
§4.3 by signature, by body and by signer, the records in reverse order, the
hash-only counted record beside an `UNPROVEN` and a stranger's carrier, a
second window short of a sender, a return to an earlier key, and the
retired key's dispatch with no gap before it. Court f3d8c631.

**Round 2.** Both implementations' round-1 builds ran unchanged with zero
divergences on seeds 1 to 6 (3,558 comparisons each) and zero disagreements
beyond the corpus (31,302; 29,188 probes). Wording folded: §1 defines the
invalid input by the reader of `galeed.roster/1` §1 and names the seated
member's own bench, whatever other members of the pool name; §7a.3 says
"another version"; §9.0 says that the ledger's membership is read off the
report and its members from the carried bytes, and that §10.4 echoes the
root; §9.2's covering basis declares a non-empty set of emitters; check 4's
parenthetical reads a succession from nobody under a basis that declares no
chain, registry, block, or sender under which it was anchored; §12's stray
anchor names its three cases (bytes no counted undiscarded record carries;
bytes that are no entry; the retired key's own entry graded by `galeed/1`
§8.2) and the ledger read short says that a door holding no dispatch does
not open. The corpus grew to 595: the omitted sender with the dispatch in
hand (`GREEN`), two successions listed after the dispatch (`GREEN`), and
the bad-signature mutation now inside `sig`. Branch arms 477, one
unwitnessed (the `__main__` guard). Court fbf1cd5f.

**Round 3.** Both implementations ran their round-2 builds unchanged with
zero divergences on seeds 1 to 6 (3,570 comparisons each) and zero
disagreements beyond the corpus (15,698; 9,745 probes). The readers and
both seats found three sentences claiming more or less than the predicate:
§1's pool copy ("the latest such entry") named no order and no moment, and
now names the one at the greatest `seq` among those anchored before the
seating, frozen with the seating as §12 freezes a judge's own array; check
4's parenthetical named the axes one at a time where `galeed/1` §9.4 asks
them together of one `chains` object, and now does the same, as does the
ledger read short of §12; §12's stray-anchor sentence charged every entry
the retired key signed where only one at a position after the hand-off is
graded, an entry at a position the key held being an ordinary late anchor.
The harness contract's reason for its closed domain list is this law's
list and the surface it measures. The corpus grew to 596 with the retired
key's late anchor of a position it held (`GREEN`). Branch arms 477, one
unwitnessed. Court f9fbca9b.

**Round 4.** Both implementations ran their builds unchanged with zero
divergences on seeds 1 to 6 (3,576 comparisons each) and zero
disagreements beyond the corpus (1,517; 621 probes). Two sentences were
read once more: §1's pool copy named no chain for "before the seating",
and now takes the earliest counted anchor by block on the seating's chain
and by `blockTimestamp` from another chain; §12's ledger read short used
`galeed/1` §9.4's "reach", which reads no registries, and now holds the
chain, block, emitter, and sender together as check 4 does. The corpus grew
to 597 with the retired key's late conflicting entry at a position it held
(an equivocation, `BROKEN_LEDGER`). Court 0efa3d8b; the law reader read the
two sentences once more and found them one way; the texts were named.

**Naming.** §13.4 names the `galeed/1` core `0x58b621c37880c60ff88380c6a90c16f6eeb18a24fc31949bd31796ee770e4a0d` and §13.5 names the
papers core's release digest

    0xbb609940c971aebc55ece09242ee6e73904fcb0c0e31b426a2f817acc61b33d9

computed by `criterion-digest-papers.sh` over `gpp.py`, `gppdoc.py`,
`gppdoor.py` and that line, named on 2026-10-16 under §13.1's deferral, the
seats' probing standing beside it; the digest named on 2026-10-02
(`0xe377e2b87cd142a6e498faaf636a33e54c7a053860f48c0283b8cf03971eec89`)
is superseded and stands here. The text's own sha256 at the naming is
`cef1314c6fe76e454b927a5fbf4ce75905561802ed4a921c01857c4906b502f7`.


## Revision of 2026-10-23: the verifier's current key

**Why the text moved after its naming.** The judge ruled on 2026-10-22 and 2026-10-23 that moving a key and moving to
a later ledger law are routine acts the desk completes in one step, that a
key stolen after it was moved can do no harm anywhere, and that the laws
guard against outside attackers and set no mechanism against an operator's
own mistakes or a guild's internal affairs. The five laws were amended in
place during the development period by the judge's itemised draft of 194
changes (2026-10-23), each existing passage drawn from the base by script
and occurring once in it; the cores move with them and are named again by
the same acts, the superseded digests standing here.

**What changed.** §1 adds the caller's `current`: the note's verifier's
current key in the succession book of `galeed.roster/1` §4, read when the
document arrived, or `unresolved`. §10 check 2 compares the pass's
`verifier` with `current` (`UNKNOWN` with `VERIFIER_UNRESOLVED` where it is
`unresolved`, after the pass's own faults), §6.4 and §7.4 pair a report and
a refusal record against it (`REPORT_VERIFIER_UNRESOLVED`,
`REFUSAL_VERIFIER_UNRESOLVED`), both pairings become resolution predicates,
and §10.4's result echoes `current`; check 6 still looks the note's
verifier itself up on the bench. §9.0's lineage is the one `galeed/1` §7.4
decides; §12's paragraph on a retired key's stray anchor now says that such
an anchor counts for nothing after the retirement; §1's covenant word and
the step numbers of the roster law follow. `HARNESS-PAPERS.md` follows:
`pair` and `pair-refusal` take a last `<current>`, `door` takes
`--current`, omitting it passing `unresolved`, and the logs file carries
the book's two arrays, read for form.

### Round 0: the checkpoint

The judge's revised text was taken whole and rewrapped; §13.4 and §13.5
returned to their unnamed form. The core moved in its three files
(`gppdoor.py` check 2, the echo and the lineage call; `gppdoc.py` the two
pairings; `gpp.py` the arguments and the logs form). The generator threads
`current` through every door and pairing case that is no misuse, the
note's verifier unless the case names another, and adds the boundaries of
check 2 and the two pairings against `current`, the option's spellings,
the retired key's anchors before and after its retirement, the ledger a
migration closed, and the book's arrays of the logs file: 653 cases, the
criterion agreeing with every prediction of seed 1, the §11 census at zero
unwitnessed literals, and `bcov.py papers` at 509 arms with the `__main__`
guard alone not taken.

### Round 1: twenty seats, then the fold

The three `gpp` implementations (the Rust and Node builds brought up to the
revised text, the Python one written new from the texts alone) agreed with
the criterion and every prediction on all six seeds (653 cases each) and
over 38,909, 30,102 and 29,511 probe inputs, the Rust seat's view
self-checked against the core's report 13,997 times; no divergence. The one
contradiction the seats found was §5.3's first sentence, which kept a pass
good for its window whatever happened after it was signed, against check 2
and the section's own last sentence: the fold states that a pass expires by
time and stops opening a door once its verifier's current key is another.
The rule classes name `current` as a value that may be `unresolved` and
never absent; §1's `current` is read on the book the caller declares
(`galeed.roster/1` §9); §1's bench is every key of each verifier's record,
which the roster fold makes true; check 2's gloss says no pass is
established; check 4 names the third cause of `NOT_IN_LINEAGE` (a
succession carried only after its signer retired); §7.3 says a document a
verifier signed under a key it has left is weighed as another's and the
verifier re-signs what it has in flight; §9.0 cites `galeed/1` §4.3; §9.3
says a key that no longer held the seat at that position; §12's two bullets
read the retirement and the trim as the parent decides them. The `--current`
option of the door is an option rather than the trailing positional the
judge's item named, since a trailing positional would collide with the
optional pass path and with the rule that options follow positionals; the
two pairings take the positional the item named. `HARNESS-PAPERS.md`'s
`sign` re-canonicalizes any spelling that passes `galeed/1` §3.5 tests 1 to
5. The corpus grows to 666 cases: a dispatch's record before, at and after
a retirement first carried on another chain, a stranger's earlier carrier
that retires the key, the successor re-carrying a held dispatch, a genesis
anchored after the retirement, a late fork and a succession after a
migration admitting nobody beside their same-second twins, the logs file's
accession and declaration positions, and the door's first token read as the
note path; `service-of`'s two absent-array cases carry the book's arrays,
and the notes of two earlier cases no longer call a same-second key late.
`criterion-digest-papers.sh` says so when the law text is absent.
`bcov.py papers`: 666 cases, 509 arms, the one not taken the main guard.

### Round 2: twenty seats on the folded text, then the fold

The three `gpp` implementations, run unchanged from round 1, agreed with
the criterion and with every prediction on all six seeds (666 cases each)
and over 48,485, 32,568 and 22,728 probe inputs; none changed. Round 2 is
this law's closing round. The Python seat's mutants of its own lineage code
showed two boundaries of §9.0 the corpus left unwitnessed: a record carrying
a handing off's hash alone retires nobody, and a carrier of any verdict
retires.

The fold. The rule classes say that §7a.3 is decided from an address and a
registry logs set. §1's bench says which keys a resolved array holds is the
caller's resolution, which no check tests (the Node seat). §5.3 has a pass
stop opening a door once the note's verifier's current key is another than
the pass's `verifier`. §7.3 has a verifier that moves its key re-sign the
reports it has in flight, a refusal record whose pass was issued under the
key it left carrying no weight from the move on (the Rust seat). §7a.4
resolves `serves` as roster §5.5's array row does, without restating it,
the restatement having lagged the roster fold (reader A, the Python seats).
Check 4's parenthesis names a succession on the way to the key carried
after its signer retired (the Python seat). §12 reads retirement across
chains and records of every sender and verdict, has a dispatch the ceding
key anchored after a carrier elsewhere dated its handing off stay out of
the ledger until the successor re-carries it, and says that a basis that
widens its `senders` can take entries out of the ledger (the Node and Rust
seats). §13.4 writes the digest in backticks (reader E).

The corpus grows to 692 cases: the papers lineage's own retirement (a
hash-only early record of the succession and of the migration beside the
migration's bytes early, a key admitted only by an `UNPROVEN` or a `VOID`
record, a stranger's `VOID` or `UNPROVEN` migration retiring the root first);
a return to the root, the root retired for good at its first handing off,
beside the successor carrying the same dispatch at its retirement's second;
the key's own uncounted early carrier on another chain; the walked
authority outside the lineage at the door; retirement at 0 and at 2^53 − 1;
four `sign` preimages failing `galeed/1` §3.5 that a plain JSON reader
accepts (reader E); and the five shared-position pairs of the logs file the
corpus did not hold (reader D). Seed 1 is regenerated after the last edit
of the generator, which closes the two files round 1 left behind it (reader
E). The door notes that said "retired" of a key at its own retirement
second say the key that handed off, and "lineage trim" is the trim of
`galeed/1` §8.1. Seed 1 measures 692 cases, 509 arms, the one not taken
the `__main__` guard.

### Round 3: the confirmation and the comparator

This law closed in round 2 and was not under review in round 3. Its three
`gpp` implementations, run unchanged since round 1, agreed with the
criterion and with every prediction on all six seeds of the round-2 fold's
corpus, and agreed again after the round-3 fold through the comparator
described below (three programs by six seeds, each run exiting 0 with no
divergence and no disagreement). The corpus keeps its 692 cases; the
generator now lists, on each of the three cases that name a corpus path no
file carries, that path as `absent`.

`compare-papers.py` takes the manifest as the corpus (reader D of round 3):
every corpus path a case names must carry a file, except the paths the case
lists as `absent`, which must carry none; a corpus with no case and an
unreadable manifest are disagreements; it prints the first sixty
disagreements and exits 1 where it found any. A misuse case whose form file
is deleted, which exited 2 as the absent path does and so passed, is now a
disagreement.

### The naming

§13.4 names the `galeed/1` core
`0xbff37a5daa94411829ccb8849f2f9db4b66815a9c4d7dce7710998038b4322d9`, and
§13.5 the release digest of the `galeed.papers/1` core,
`0xd19f7736b67a533fa43ebd2eb93a979f11562829a9dec3b5ee9664a91da29fd9`, named
on 2026-10-24 on the text as it now reads, which has sha256
`0x998e7e218c1fc629c081643d1915c3a3662ac843ab46aff8471a7da8382cefe0`. The
digest named on 2026-10-16
(`0xbb609940c971aebc55ece09242ee6e73904fcb0c0e31b426a2f817acc61b33d9`) is
superseded and stands here.

## Revision of 2026-10-30: the second of the handing off

**Why the text moved after its naming.** `galeed/1` §7.4 was amended in
place on 2026-10-30 by the judge's itemised draft (the record of that law,
same section): a key has retired, besides at every record later than its
retirement, at a record of its retirement's own second that carries a byte
string passing §4.3, signed by the key, at a `seq` greater than its retiring
seq. The `galeed/1` core moved with it, so the digest §13.4 embeds moves and
§13.5 is named again by the same act, the superseded digest standing here.
This law's own text is unchanged but for §13.4 and §13.5, which returned to
their unnamed forms.

### Round 0: the checkpoint

The papers core moves by no byte of its own; `gppdoor.py` calls
`glaudit._lineage` as before and reads the revised lineage through it. Six
door expectations of the corpus moved with the core
(`retired_key_after_gap`, `disputed_alone` and
`retired_key_dispatch_certain`: the retired key's dispatch carried in the
second of its handing off is `DISCARDED`, the anchor check reads
`NOT_DISPATCHED` and the ledger check passes;
`retired_dispatch_at_retirement` the same;
`entry_after_migration_same_second` passes both checks;
`succession_after_migration_same_second` reads `UNKNOWN NOT_IN_LINEAGE`),
and `compare-papers.py` agrees with every prediction of seed 1 (692 cases).
Seeds 2 to 6, regenerated in scratch trees on the same generators, agree
with the criterion on every case of the four corpora (674 to 676 audit cases
at each seed beside the 3656 canon, 54 sign and 15 misuse cases; 692 papers,
241 evidence and 660 registry cases at each seed).


### Round 1: six seats, then the fold

Reader A found two sentences of this text describing the rule of 2026-10-24:
§10 check 4's parenthetical ("carried only after its signer retired") and
§12's bullet on a retired key's anchors ("every anchor it sends in a block
whose timestamp is later"), both falsified by the corpus's own moved cases
(`xr_succession_after_migration_same_second` reads `NOT_IN_LINEAGE` from a
succession carried in the retirement's second). Both now name the parent's
predicate: records at which the signer had retired, the handing off's own
second beside the later block, the ledger read as its keys anchored it at
records at which they had not retired. Reader D found that the revision had
left §10.2 check 5's "some" without a witness (`disputed_beside_clean`'s
disputed dispatch became `DISCARDED` and its note false): the case is
rebuilt with that dispatch re-carried by the successor in the second of the
handing off, a ledger entry and disputed, and
`disputed_alone_successor_carrier` is added (693 cases); the corpus README
follows (reader E). The three `gpp` implementations, brought up to the
revised `galeed/1` text in their §9.0 view, agreed with the criterion on
every case of six seeds and over 16,000, 12,688 and 6,000 door probes. Seeds
2 to 6, regenerated on the folded generators, agree with the criteria on
every case of the four corpora (706 to 708 audit cases at each seed beside
the 3,656 canon, 54 signing and 15 misuse cases; 693 papers, 242 evidence
and 660 registry cases at each seed). The three seats' programs, run
unchanged over the folded corpora, agreed with the criterion and with every
prediction on seeds 1 to 6; the fold moved no answer of the criterion, so
round 1 is this text's closing round, closing with the parent's.


### The naming

§13.4 names the `galeed/1` core
`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d`, and
§13.5 the release digest of the `galeed.papers/1` core,
`0xfcc4ee4905921f5dc815f47c6b0cf38505c29ca7dc6b27e4b298e097faf60759`, named
on 2026-10-30 on the text as it now reads, which has sha256
`0xc4a05f6553b99ff7a6a32e51b74bb960cff46ef7f0c2f2944a67b3954512f14e`. The
three files of `papers-py` are byte for byte those named on 2026-10-24; the
digest moved with the `galeed/1` core digest it computes over. The three
`gpp` implementations, their §9.0 view brought up to the revised `galeed/1`
text, agreed with the core on every case of six seeds and over 34,688 door
probes, and again unchanged over the folded corpus. The digest named on
2026-10-24
(`0xd19f7736b67a533fa43ebd2eb93a979f11562829a9dec3b5ee9664a91da29fd9`) is
superseded and stands here.

## Textbook revision of 2026-11-16: the logs a door's checks read

The joint campaign measured on Sepolia that the first reading of a ledger
grows with the number of its anchors: a caller tests every log the basis
enumerates against the parent's §9.1 and §9.3, each anchor costing two
account-state queries, while the result rests on a few of them. The judge
ruled on 2026-11-16 that the next round builds a fast path for the checks
that decide admission, and that the text first carries the permission for
it, a conditional sentence that leaves every predicate as it is.

One bullet was added to §12, after «A verdict reaches as far as its basis.»,
under the name «A door may test only the logs its checks read.». A caller
that obtained every log the completeness rule of `galeed/1` §9.4 enumerates
may hand §10 an input whose anchor set carries a record only for each log it
tested against `galeed/1` §9.1 and §9.3, where no check of §10.2 would take
another state or another token whichever of the untested logs are anchors
and whatever verdicts `galeed/1` §9.3 gives them. Whether that holds is
decided before §10 runs, from the hashes the untested logs name, the bytes
they carry and the records in hand; where it cannot be so decided, the door
is decided on a conforming anchor set or is not decided, so a door that
cannot decide shows that and starts no audit of its own. Such an input
serves §10 alone: it is no anchor set of `galeed/1` §9.4, a log it leaves
untested is no failure of the scan, and the label, the lists and the entry
count of a report taken over it are presented as no report of the parent's.
Every check still reads the input the caller handed it (§9.0).

The bullet states no predicate: §9 and §10 are as they were, and so is every
check's condition. `galeed/1`, `galeed.roster/1`, `galeed.venue/1` and
`courtevidence/1` are untouched; the parent's completeness rule binds what a
verifier obtains, and the bullet names the input it allows as no anchor set
of that rule. The verifier's inbox keeps the full audit input it stores (the
judge's ruling of the same day). The core is the one §13.5 names:
`criterion-digest.sh` recomputes
`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d` and
`criterion-digest-papers.sh` recomputes
`0xfcc4ee4905921f5dc815f47c6b0cf38505c29ca7dc6b27e4b298e097faf60759` over
`papers-py` unchanged in every byte, the roster and evidence digests
recomputing as their laws name them; `papers-corpus/gen.py --seed 1`
rebuilds the committed corpus byte for byte; `compare-papers.py`, the
criterion against the predictions, reads zero at seeds 1 to 6; the 76
recordings of `galeed-core/fixtures` replay through `scan-py/scan_replay.py`
to their expected outputs. No corpus input, prediction or answer moved. The
text's own sha256 after this revision is
`0x4c1890459a58c591b8bec71107cda3c35bb2e075284d36a37721ae65cfffbd18` (before
it, `0xc4a05f6553b99ff7a6a32e51b74bb960cff46ef7f0c2f2944a67b3954512f14e`).
