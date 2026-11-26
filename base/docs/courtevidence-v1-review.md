# courtevidence/1: the review record

The convergence of `courtevidence/1` (docs/courtevidence-v1.md) is run the
way the family's other laws were run: adversarial readers and independent
implementations written from the text and HARNESS-EVIDENCE.md alone, one
round at a time, every finding folded in one pass, until the readers
report nothing open and the implementations reach zero divergences with
every closed boundary witnessed on both sides. The law replaces the
manifest shape ARCHITECTURE K3 carried and the product's own reading in
`crates/galeed-evidence` (NOTES.md). By the judge's ruling the criterion
measures the manifest, the recipient form and the pick, and never the
encryption itself; the law marks the scheme `[O]` and says the freeze
certifies none of it.

## Round 1: two implementations, one reader, one corpus auditor

Implementations: Rust and Node.js, each consuming `galeed/1` through the
frozen core as a black box and writing the law's own predicates from the
text. Both reached zero divergences on the 112-case corpus at seeds 1 to 4
on their first comparison run, and beyond the corpus (Rust 6,700 fuzz
inputs and 39 probes, Node 12,460 and 54) found no disagreement. Both
confirmed the recipient form against the age specification: Bech32 with
BIP-173's constant, never Bech32m; four padding bits, zero; lowercase
alone, a deliberate narrowing of BIP-173 that matches what age emits.
Reader: one adversarial reading against `galeed/1`, `galeed.papers/1`,
`galeed.venue/1`, the frozen audit core, the design and architecture
documents, the product's NOTES and crate, FAMILY-LITERALS, the
commissioning request and the age sources on the machine (20 findings);
the corpus auditor found 10 unwitnessed sides, 17 hand re-derived
predictions with no disagreement, and that the criterion re-implemented
the `subjectRef` form, which the core already carried. The
implementations reported 42 text findings between them.

Folded (commit after this record): file items list plaintext bytes, so
that one manifest stands for every recipient and a new `keybinding`
changes no digest (§2.2, §2.4); whether a file must be encrypted at all is
the standing orders', the law fixing only the scheme and the recipient of
every encryption performed (§3, §6); a case with several seats runs the
pick once per seated judge, one ciphertext per recipient, the stanzas
being exactly the picked recipients plus optionally the producer's own
identity (§3, §3.1); a small-order X25519 point is a recipient §3.2
accepts and age refuses, and a tool fails loudly and never aborts (§3.3);
a third rule class `[O]` for §3.1 and §3.3; §3.2 rewritten with one extent
of "data part", the fifty-eight characters, the constant 1 against
Bech32m, the four zero padding bits, the ASCII character count, the
predicate over scalar values, one token and no order, and the narrowing
named; §4.1 says how the ledger entries are found beside the report
(neither `excluded` nor `malformed`, equivalently `unanchored` under the
empty anchor set) and reads `body.recipient` and `body.effective` from the
entry's own bytes; §4.2 takes `top` among the bindings, states the reasons'
order, rewrites the `fork` and `gap` glosses to what the predicates say
(an equivocation of any two entries at `top`, a hole anywhere), drops
the label parenthetical from `broken`, proves rule 5's uniqueness, says a
binding with `recipientForm` false occupies its position, and replaces the
false partial-ledger sentence with the truncation caveat and a §6
"Freshness" bullet; `spec` of another form, `note_md` written `null`, the
absence of any relation between `bytes` and `sha256`, the vacuity of
`produced` over no items, and the charset shortcut's precondition stated
(§1, §2); §1's manifest-digest clause no longer contradicts §7; §5 names
the eight `galeed/1` §3 tokens; §8.1 adds the file-item view and the
`[O]` exclusion. HARNESS-EVIDENCE: only `pick-recipient` names a file
form, `digest` answers every readable file, the consequence clause
restored, the `NO_LABEL` branch stated unreachable, the pile spelling
decided on the decoded string, `null` under both `note_md` tokens. The
criterion now takes the `subjectRef` form from the frozen core. The corpus
grew from 112 to 137 cases: the order pairs, `top` among the bindings with
an equivocation above it, shared-`prev` equivocations at and away from
`top`, both `entry_id` orders of an equal-`seq` fork by deterministic
search, the Bech32m spelling, a non-ASCII recipient, `note_md` `null`
inside a `hash` subject, a prose subtree inside `subjectRef`, every
argument count, no command and an unknown command; the README carries the
boundary list §8.1 makes a precondition.

Design changes the fold records for the freeze: desk-v2-design §4.4 and
ARCHITECTURE K3 withhold the pick for a gap or a fork and must add the
`broken` reason the product already implements; the judgment's `evidence`
element's extension member `party` (the `Committed` sender) collides with
the manifest's `party` and is renamed `committedBy`; FAMILY-LITERALS'
`courtevidence/1` entry sources the shape from the law, not from
ARCHITECTURE K3; the product's `gev` fixture spells five things
differently from the harness (token spellings, the missing/closed split
in file items, the index, `recipientForm`, the command names) and moves to
the harness.

## Round 2: the reader on the revised text

The reader re-read the revised text: 14 of 20 settled, 3 partly, 3 design
or fixture items recorded, 11 new. Folded: the judge's root is the address
its ledger opened under, never the seat's current signing key (§4.1, §6);
the seats of a case are independent and a withheld pick at one seat fails
no other (§3); `produced` is one finding over the whole manifest and a
mistyped item is cured by a new manifest while the venue's window is open
(§2.2); the stanza rule allows one ciphertext to serve several seats and
any identity the producer controls (§3.1); evidence committed before any
seat exists is encrypted at delivery (§3.3); the small-order test is over
the shared secret (§3.3); rule 2's shared-`prev` clause states when such a
pair reaches it, and the corpus gained the shape where the top binding is
the pair's upper entry; which seats a case has is the venue's record (§6);
`note_md` of the `hash` kind named beside the manifest's own; the spec
literal named as no answer token; a binding's members present by
`galeed/1` §4.3 step 12. Round 2's implementations and the corpus auditor
run on this text.

Deferred by the judge's scoping: a `decrypt` command over ciphertexts the
reference age tool made, which would let the freeze certify interoperation;
the law states that the freeze certifies none of §3 and the product's own
journey carries the roundtrip and decrypt fixtures. Round 2 runs the two
implementations updated from the revised text and the reader on the
revised text.

## Round 3: the reader's confirmation pass

The reader re-read the round-2 fold: 11 of 11 settled, 5 new, all in §3
and §3.1 and all `[O]`, none touching a measured answer. Folded: §3's
opening reads on a producer's encryption for delivery to a judge, says the
judge's key opens it (since §3.1 permits the producer's own stanza, "only"
was false), and puts a party's own copies outside the law; the recipients
§4 picks are the recipients a producer's ciphertexts name, and a producer
that encrypts nothing breaches nothing here (the universal read as an
obligation to encrypt); §3.1's stanza rule is over the stanzas present
(each names a picked recipient of the case or the producer's own identity,
none twice) so that one ciphertext may carry one seat's recipient, several
or every seat's, and a withheld seat is named by none (the distributive
phrasing had required every seat's stanza in every ciphertext, which §3
permits a producer not to do); §3.3 says a seat that changes hands is a
new judge with a root of its own, picked for as at any first delivery,
the earlier judge's ciphertexts staying as they are; §3.1's disclosure
clause says what a stanza count discloses, how many keys open the file and
never which or whose. The reader would freeze the stanza rule as it now
stands: per seat or shared at the producer's choice, any identity the
producer controls, and the set closed beyond those two.

## Round 2: the implementations, the corpus auditor, and the freeze

The two implementations, updated from the revised text alone, reached zero
divergences on the 138-case corpus at seeds 1 to 4, and beyond it (Rust
7,500 fuzz inputs and 66 hand-built probes, Node 18,000 and 114, a fork
laboratory planting one equivocation at, below and above `top` on both of
`galeed/1` §8.4's grounds among them) found no disagreement. The corpus
auditor verified the README's 22 rows and one slug that named the wrong
shape. The implementations reported 11 text findings between them, none
changing an answer. Folded: the producer obligations that the round-1 fold
had put into `[D]` rows and §3's preamble are marked `[O]` (§2.2's
plaintext clause, §2.4's cure, §3's opening); §3.2 says "at or below
U+007E" in place of "ASCII" and names BIP-173's group packing and
human-readable-part expansion; §4.1 states the injectivity of `entry_id`
it rests on; §5's register clause ends at the family. The harness says
`recipient-check` answers the form and never usability, that the pile
reader's refusals share one observable, and that the file bound is what
bounds the elements. The corpus grew to 140 (the same ledger read under
the successor's key as root, which answers `gap`; an escaped pile
element). On the grown corpus the two implementations' round-2 artifacts
ran again at seeds 1 to 4: zero divergences, zero prediction differences.

## Freeze

On that state §8.5 names the core's release digest,
`0xae6a5338cd378f1660214d29d151db1c4e7693518bdd93e1ca8d6fbdc52ed26b`,
computed by `criterion-digest-evidence.sh` over `gev.py`, `gevlaw.py` and
the `galeed/1` core digest, named on 2026-09-14. The freeze certifies none
of §3: the age roundtrip and decrypt fixtures are the product's own
journey, and a `decrypt` command stays deferred by the judge's scoping.
The design changes the rounds recorded (the `broken` reason, `committedBy`,
the pick over the ledger's genesis root) went into the Desk documents in
the same commit.

## Textbook revision of 2026-10-14: the covenant

The English name of the `amanah` on the face of the text is **covenant**
(Covenant at the head of a sentence), where it was standing orders; the
spec token `amanah` and every member name are as they were, and the
Chinese 判法 is untouched. In `courtevidence/1` eight passages (one in §2.2, two in §3 and five in §6) changed, every one a
noun phrase and none a predicate; the article and the verb follow the
singular ("the covenant names a bench", "the covenant's and the forum's").
The core §8.5 names is unchanged: `criterion-digest-evidence.sh` recomputes
`0x69ad124501f7d1a0e6a64f2268b21547aad2c206cb9137769892944864155d3b` over
`evidence-py/` and the `galeed/1` core unchanged in every byte; no corpus input,
prediction or answer moved, the corpus vectors that carry the words
"standing orders" inside an entry body being sample bytes the law does
not read. The text's own sha256 after this revision is
`20b5fee78785ed5dcdd2c277410a1f52f9388bb050fbd0406046c879d7261dd7`.

## Revision of 2026-10-16: the pick over an audit input, and the hole

**Why the text moved after its naming.** The pick read a pile; the parent's
revision of 2026-10-16 made the chain the ledger, and a producer that wants
the judge's current key scans the chain and audits what it found. The judge
ruled that this law be amended in place with its parent and its core
re-named by the same act of §8.5, the superseded digest standing here. What
changed: §2.2's file item gained the optional `zikaron` object (`root`,
`chainId`, `tx`, `entry`; token `E_FILE_ZIKARON`), `E_FILE_CLOSED` being
"beyond the five"; §4.1 reads a `galeed/1` audit input whose root is the
judge's root address, the ledger entries being the carried byte strings
whose `entry_id` is in `report.anchored`, and a file that is no audit input
answers `unread`; §5 and §6 follow; §8.4 and §8.5 are in the unnamed form
until the naming. `HARNESS-EVIDENCE.md` follows (`pick-recipient
<audit.json>`, `unread`).

**Round 1.** Two implementations written from the text, the parent's cited
sections and the harness alone (Node.js with the runtime's SHA-256 alone,
writing `canonical(b)`, the recipient form and the pick itself; Python with
the standard library alone), each measured zero divergences on the 173-case
corpus at seeds 1 to 6 on their first run and zero disagreements beyond it
(Node.js 58,009 inputs, Python 63,577, a fork laboratory of thousands of
combinations and the pick over mutated audit inputs among them). Both
implementations, and the law reader, found the same sentence false: §4.2
said a `one` says "the basis reached no later binding", while the rules
answered `one` with the earlier binding where the basis had reached a later
binding carried by an `UNPROVEN` record, or committed to by a counted
record that carried nothing. The fold is by design and passes the two
questions (the inversion: a hole is defined by what the scan did not read
as the seat's act, so the class closes; the victim: a producer bound by
§3.3 to the newest key encrypting to a superseded one): rule 3 fires on a
**hole**, a `SEQ_GAP` finding, or a `hash` of `report.missing` or of an
`unproven` row that is the `entry_id` of no ledger entry, of no `MALFORMED`
row and of no `EXCLUDED` row; bytes the scan read and found to be no entry
leave no hole and fall to rule 4, and a `VOID`-only carrier is nobody's act
and moves no pick. Two predictions moved (a binding carried only by an
`UNPROVEN` record; a counted record carrying nothing above the top binding:
`gap` both). Also folded, wording alone: §1 says an extra `_md` member of a
closed table opens a prose subtree the closure test refuses under its own
token; §4.1's opening sentence and its `unread` clause; §4.2's rule 2 gloss
(rule 3 answers first where the scan has a hole), the closing paragraph
(gapped and broken answers `gap` unless rule 2 answered `fork`; what a `one`
says); §8.1 and §8.4. The corpus grew from 173 to 198 cases: the `evm`
table's members at each form and absence, `EVM` as an unknown kind, the
extra `_md` members at the root, in a file item and in `zikaron`, the
retired key's binding certain and after a hole, `ROOT_MISMATCH` alone, a
hole above the top, a false recipient form at the top above a valid
binding, the ledger's binding beside a root-carried stranger's entry, a
recipient with a quotation mark and a backslash, a binding at seq 2^53 − 1,
a shared-prev pair beside a hole, the `UNPROVEN` record of a hash the ledger
holds and a stranger's `UNPROVEN` record (no hole), the counted anchor of
nothing at any position (a hole), `recipient-check -h` and a file named
`--`; the stale `piles/` directory of the earlier input shape is deleted.
Court f3d8c631.

**Round 2.** Both implementations' round-1 builds showed the three
divergences the folded hole rule makes (`one` where the rule answers
`candidates` with `gap`: a binding carried only by an `UNPROVEN` record, a
counted record carrying nothing, a `MISSING` hash above the top), and zero
after the one predicate on seeds 1 to 6 (1,188 comparisons each), with zero
disagreements beyond the corpus (35,603; 66,011 probes, the Node seat
measuring that the rule's other grammatical parse would move 392 of 7,920
hole-lab picks). Wording folded: rule 3 carries the commas that bind its
qualifier to both hashes; its gloss puts the causes on their limbs (a
position below the greatest that no ledger entry filled; a commitment whose
bytes the scan did not read in a counted record), says that `MALFORMED` or
`EXCLUDED` bytes a counted record of a lineage key carried are rule 4's
finding, so that `GAPS` and `one` stand together, and that a later binding
whose bytes only a `VOID` record or only discarded records carry, and whose
hash no counted record of a lineage key committed to, moves nothing; §4.1
answers `gap` where the successor's ledger holds a binding and rule 2 has
not answered, `none` where it holds none, and defines the invalid input by
the reader of `galeed.roster/1` §1; the closing paragraph says what a `one`
says (the scan read bytes under every commitment its report lists as
`missing` or `unproven`); §1's prose-subtree clause covers a `_md` key
below any member whose value is an object or an array, decided by the row
that reads the member. The corpus grew to 210, twelve pick cases on the
hole rule's sides. Court fbf1cd5f.

**Round 3.** Both implementations ran their round-2 builds unchanged with
zero divergences on seeds 1 to 6 (1,260 comparisons each) and zero
disagreements beyond the corpus (27,940; 16,243 probes). The glosses of
rule 3 were read against the predicate once more: its closing sentence
left out the root's own `UNPROVEN` record (a later binding whose bytes only
a `VOID` or a discarded record carries, beside an `UNPROVEN` lineage record
committing to its hash and carrying nothing, is a hole; 72 hole-lab inputs),
and now requires that no counted or `UNPROVEN` record of a lineage key
committed to the hash; the positional limb names records that did not
count beside those the trim discarded; "rule 4 or rule 5 answers it" said
more than a `GAPS` label allows and now reads "rule 3 does not answer it";
§4.1's `gap`/`none` sentence holds where the current key opened no ledger
of its own (`galeed/1` §7.5) and says so; §1's prose-subtree clause names
the extra member of a closed table or of a `subjectRef` beside the members
below which a `_md` key may sit. The corpus grew to 212: a `VOID`-only
middle binding (`gap`) and a `VOID`-carried later binding beside an
`UNPROVEN` no-bytes record of its hash (`gap`). Court f9fbca9b.

**Round 4.** Both implementations ran their builds unchanged with zero
divergences on seeds 1 to 6 (1,272 comparisons each) and zero
disagreements beyond the corpus (4,235; 1,273 probes). Rule 3's closing
sentence was read once more: a later binding whose bytes only a `VOID` or a
discarded record carries leaves no hole of its own, yet where a ledger
entry sits above it its empty position is limb 1's hole like any other,
and the sentence now says so. The corpus grew to 213 with that shape
(`gap`). Court 0efa3d8b; the law reader read the sentence once more and
found it one way; the texts were named.

**Naming.** §8.4 names the `galeed/1` core `0x58b621c37880c60ff88380c6a90c16f6eeb18a24fc31949bd31796ee770e4a0d` and §8.5 names the
evidence core's release digest

    0xab6adc2620d5ee25c1899cb447dbf6dff1111a1826b4cf3164b016ecd4ab3d4f

computed by `criterion-digest-evidence.sh` over `gev.py`, `gevlaw.py` and
that line, named on 2026-10-16; the digest named on 2026-09-16
(`0x69ad124501f7d1a0e6a64f2268b21547aad2c206cb9137769892944864155d3b`)
is superseded and stands here. The text's own sha256 at the naming is
`3b154794d3119e3382b721a353686cbd91e05468c19d6d90cce111875b17bfa3`.


## Revision of 2026-10-23: the core beneath

**Why the text moved after its naming.** The judge ruled on 2026-10-22 and 2026-10-23 that moving a key and moving to
a later ledger law are routine acts the desk completes in one step, that a
key stolen after it was moved can do no harm anywhere, and that the laws
guard against outside attackers and set no mechanism against an operator's
own mistakes or a guild's internal affairs. The five laws were amended in
place during the development period by the judge's itemised draft of 194
changes (2026-10-23), each existing passage drawn from the base by script
and occurring once in it; the cores move with them and are named again by
the same acts, the superseded digests standing here.

**What changed.** One sentence of §3.3 (a case seat that passes to another
judge is a new judge with a ledger and a root of its own), and the
`galeed/1` core this law embeds, whose audit now retires a key at the
smallest block time, on any chain and whatever the record's sender and
verdict, of a record carrying a succession or migration it signed. The two files of this core do
not change; its digest moves with §8.4's line. The harness contract loses
the parenthesis that named the `galeed/1` core a candidate.

### Round 0: the checkpoint

The judge's revised text was taken whole; §8.4 and §8.5 returned to their
unnamed form. Four cases of the corpus carried their entries at increasing
block times, so that under the revised core the root's records after its
succession no longer count: `lineage_successor`,
`retired_key_binding_certain_broken`, `retired_key_binding_after_hole_gap`,
and `root_mismatch_alone_broken` now carry their entries in one second, as
their notes intend, and two new cases keep the later times and witness the
other side (`successor_binding_carried_by_retired_root`,
`retired_key_binding_after_retirement`, each `pick` `none`): 215 cases, the
criterion agreeing with every prediction of seed 1.

### Round 1: twenty seats, then the fold

The three `gev` implementations (the Node program unchanged since 2026-10-16,
the Python one split around the black-box core, the Rust one new) agreed
with the criterion and every prediction on all six seeds (215 cases each)
and over 28,177, 32,289 and 26,962 probe inputs; no divergence. Rule 3's
glosses claimed more than the predicate decides once a lineage key's record
can be discarded for its retirement: the fold reads "a counted record that
`galeed/1` §8.1 did not discard" for the hard finding and "no counted or
`UNPROVEN` record undiscarded by that trim" for the binding that is no act
this ledger records. §3.3 says a case that seats another judge seats a new
judge with a ledger and a root of its own, and a judge whose key moves is
the same judge under the same root; §6 says a ledger closed by a `migration`
answers with its last binding. The Python seat measured that a chain whose
clock runs behind can retire a key before its last binding's record, so the
pick falls back to an earlier binding with no hole; the predicate is right
not to read `DISCARDED`, and the remedy is the seat's block-time ordering
`galeed/1` §5.7 now states. The corpus grows to 229 cases: that fall-back
and its counted and re-anchored twins, a ledger closed by a migration with
a binding and new-law bytes above it at and after its second, a retired
root's `UNPROVEN` and hash-only commitments at and after its second, and
the root's own binding anchored after its retirement and re-anchored by
the successor.

### Round 2: twenty seats on the folded text, then the fold

The three `gev` implementations, run unchanged from round 1, agreed with
the criterion and with every prediction on all six seeds (229 cases each)
and over 35,857, 39,694 and 39,296 probe inputs; none changed. Round 2 is
this law's closing round.

The fold. §3.3 ends the new judge's sentence with its own colon clause and
says in a sentence of its own that a judge whose key moves by a succession
is the same judge under the same root, its bindings standing until a later
one (readers A, the Node and Rust seats). Rule 3's second limb names bytes
read only in records the trim of `galeed/1` §8.1 discarded beside those
that did not count, bytes the scan read that are no entry leave no hole
since no record can make them an entry of this ledger, a later binding whose
bytes only `VOID` records or discarded records carry is no act of the
ledger, and the gap names what is still to be fetched or re-anchored (the
Node and Rust seats). §6's migration bullet speaks where the pick is `one`,
of the last binding the ledger holds as read under the basis, and says that
no key re-anchors a binding an earlier record of the migration discarded
(reader A, the Rust and Python seats). §8.4 writes the digest in backticks
(reader E).

The corpus grows to 241 cases: the retirement by a stranger's counted
record and by the root's `UNPROVEN` record on another chain (reader D); a
migration first carried `VOID` on another chain before the last binding;
the retired root's records beside the successor's commitment to their hash,
each a second after the retirement and at its second (bytes of a later
binding, junk, a stranger's binding, and the same under an `UNPROVEN`
commitment: a hole, no hole, and rule 4's hard finding); and a later
binding carried only by a `VOID` record and a discarded one (the Node and
Rust seats).

### Round 3: the confirmation and the comparator

This law closed in round 2 and was not under review in round 3. Its three
`gev` implementations, run unchanged since round 1, agreed with the
criterion and with every prediction on all six seeds of the round-2 fold's
corpus, and agreed again after the round-3 fold through the comparator
described below (three programs by six seeds, each run exiting 0 with no
divergence and no disagreement). The corpus keeps its 241 cases; the
generator now lists, on each of the three cases that name a corpus path no
file carries, that path as `absent`.

`compare-evidence.py` takes the manifest as the corpus (reader D of round
3): every corpus path a case names must carry a file, except the paths the
case lists as `absent`, which must carry none; a corpus with no case and an
unreadable manifest are disagreements; it prints the first sixty
disagreements and exits 1 where it found any.

### The naming

§8.4 names the `galeed/1` core
`0xbff37a5daa94411829ccb8849f2f9db4b66815a9c4d7dce7710998038b4322d9`, and
§8.5 the release digest of the `courtevidence/1` core,
`0x587a92ea4c5919bf6aa227b77446d477539bdf9d31392edf0a11bce08ea73bb5`, named
on 2026-10-24 on the text as it now reads, which has sha256
`0x0ea6ec89a812563faa84c90b3074db171eca2b17042ba6728bf6ca25da7906a1`. The
digest named on 2026-10-16
(`0xab6adc2620d5ee25c1899cb447dbf6dff1111a1826b4cf3164b016ecd4ab3d4f`) is
superseded and stands here.

## Revision of 2026-10-30: the second of the handing off

**Why the text moved after its naming.** `galeed/1` §7.4 was amended in
place on 2026-10-30 by the judge's itemised draft (the record of that law,
same section): a key has retired, besides at every record later than its
retirement, at a record of its retirement's own second that carries a byte
string passing §4.3, signed by the key, at a `seq` greater than its retiring
seq. The `galeed/1` core moved with it, so the digest §8.4 embeds moves and
§8.5 is named again by the same act, the superseded digest standing here.
This law's own text is unchanged but for §8.4 and §8.5, which returned to
their unnamed forms.

### Round 0: the checkpoint

The evidence core moves by no byte of its own. Three expectations of the
corpus moved with the core (`retired_key_binding_certain_broken` and
`retired_key_binding_after_hole_gap`: the ceding key's binding at a position
after its handing off, carried in that second, is `DISCARDED` and the answer
is `none`; `migration_binding_above_same_second`: the binding above the
migration carried at its second is `DISCARDED` and the answer names the last
binding below it), and `compare-evidence.py` agrees with every prediction of
seed 1 (241 cases). Seeds 2 to 6, regenerated in scratch trees on the same
generators, agree with the criterion on every case of the four corpora (674
to 676 audit cases at each seed beside the 3656 canon, 54 sign and 15 misuse
cases; 692 papers, 241 evidence and 660 registry cases at each seed).


### Round 1: six seats, then the fold

Readers A and D found no word of this text the revision falsifies. Reader E
found that the three moved expectations had taken rule 4's only certain
`AUTHORITY_MISMATCH` witness with them and left three rows of the corpus
README untrue: `root_binding_carried_by_successor_same_second` is added (the
root's binding at the position after its handing off, carried by the
successor in that second, a ledger entry signed out of office: `candidates`,
`broken`; 242 cases) and the README rows follow. The three `gev`
implementations, unchanged, agreed with the criterion on every case of six
seeds and over 4,000, 7,560 and 10,951 picks. Seeds 2 to 6, regenerated on
the folded generators, agree with the criteria on every case of the four
corpora (706 to 708 audit cases at each seed beside the 3,656 canon, 54
signing and 15 misuse cases; 693 papers, 242 evidence and 660 registry cases
at each seed). The three seats' programs, run unchanged over the folded
corpora, agreed with the criterion and with every prediction on seeds 1 to
6; the fold moved no answer of the criterion, so round 1 is this text's
closing round, closing with the parent's.


### The naming

§8.4 names the `galeed/1` core
`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d`, and
§8.5 the release digest of the `courtevidence/1` core,
`0xe66eb68d47d5dd03767eb7728e5610f1a9a9a3a9cc0a6dfeb5ab559e1f1b5d15`, named
on 2026-10-30 on the text as it now reads, which has sha256
`0xfc3ba8f768be6fe42bdf94abc68c5a5fc7fa8b0fa1c4eb1dd01121714c65ce8f`. The
two files of `evidence-py` are byte for byte those named on 2026-10-24; the
digest moved with the `galeed/1` core digest it computes over. The three
`gev` implementations, unchanged since 2026-10-23, agreed with the core on
every case of six seeds and over 22,511 picks, and again over the folded
corpus. The digest named on 2026-10-24
(`0x587a92ea4c5919bf6aa227b77446d477539bdf9d31392edf0a11bce08ea73bb5`) is
superseded and stands here.
