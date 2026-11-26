# galeed/1 review record

The earlier `galeed/1` (an essay, two textbooks, and a Rust core built from
construction documents) is superseded and was never published under. This
record follows the new text, `docs/galeed-v1.md`, from its first draft to
its freeze, under the standard `zikaron/1` set: the text is written first,
a criterion candidate and a corpus are built from it, independent
implementations are written from the text alone, and every divergence is
read back into the text until none remains.

## Where the text came from

The text inherits `zikaron/1` section by section wherever the two laws say
the same thing (notation, identity, canonical form, envelope, signing,
chain, audit, anchoring, proof kits, rejection tokens, freeze) and rewrites
what the judge's ledger states differently: the envelope key `judge`; seven
bodies (`genesis`, `amanah`, `judgment`, `resignation`, `annotation`,
`succession`, `keybinding`) with an open `subjectRef` and a closed
`category`; one signing domain; a four-input audit (no adoption evidence);
a lineage with one reading; a two-member scan basis; and an anchor law that
is neutral toward venues, the registry form being emittable by any contract.
`amanah` (אֲמָנָה, Nehemiah 9:38 to 10:39) is the token for the seat's standing
orders.

## Round 0: the derived text and its criterion

The criterion candidate (`galeed-conformance/impl-py/`) and the corpus
generator were derived from the twin's under the same substitutions; seed 1
yields 3,511 canon, 26 sign and 201 audit cases, every closed vocabulary
witnessed, and the branch-arm measure over the criterion leaves the same
classes of unwitnessed arms the twin's audit classified (harness misuse,
arms the law makes unreachable, cryptographic arithmetic on inputs the
range tests exclude, and one skeleton test the charset test precedes).

## Round 1: ten readers of the derived text

Seven adversarial reviews of the text (canonical form and signing;
envelope and bodies; chain and audit; anchoring and venue neutrality; a
paragraph-by-paragraph diff against the twin; a third opinion over every
hand-written corpus case; an ecosystem-fit reading against the venue,
verifier, roster, and company documents) and three implementations written
from the text alone (Rust, Node.js with its own Keccak and secp256k1, a
second pure Python) ran against the round-0 text and criterion. The three
implementations converged at once: 7,249 comparisons each, with zero, one,
and one divergence, the one being the harness's silence on a repeated
member name in the audit input file. Their own probes beyond the corpus
found one criterion fault: a basis with `fromBlock` above `toBlock` was
labelled, where §9.4 says it is no basis; the corpus had never built one.

The reviews found 118 items, of which about thirty were readings the text
left open and the rest were sentences the twin's freeze had carried and its
core had settled in practice. Every one was folded into the text in one
pass, the criterion, the harness, and the corpus following. The material
rulings, each one sentence in the text:

- Grammar: a shared triggering byte is broken in the order `E_DEPTH`,
  `E_NUMBER`, surrogate, grammar; raw C0 bytes in strings fail test 2;
  U+FEFF is a scalar except at byte 0; tests 3 to 5 are whole-value
  sweeps; a `spec` of another form fails `E_SPEC`.
- Bodies: an unknown `kind` is tested for a token `kind` and nothing more;
  the kind tables travel to `resignation`; every array may be empty; a
  form that repeats a §3 predicate has no reachable failing side; the one
  stated relation is `clause` iff `unlawful-subject`; enumerated values
  match by byte equality; family laws add reading tests and never entry
  predicates; extra members supply no output of the grammar at all.
- Chain: a succession moves authority only when its `judge` is the key in
  office, so a retired key cannot win a fork by hash order; position 0
  carries no authority test; the link at a fork is satisfied by any twin;
  the lineage is extended by `to`.
- Audit: the report's members and row shapes are in the law; the anchor
  record's seven forms are stated and the no-label test covers root,
  unavailable set, and basis; the basis has one spelling per scan (sorted
  arrays, no repeats); the dedup key carries `blockNumber`; the unavailable
  set of item 10 is the trimmed one; an `UNPROVEN` record of a hash already
  produced or counted moves no label; three informational lists are added,
  `ANCHORED` (so that "in force at block B" is readable from a report),
  `UNKNOWN_TYPE` (the list §6.8 requires of a claim of silence), and
  `MALFORMED` (so that `MISSING` over bytes in hand is distinguishable).
- Anchoring: the sender is the address recovered from the signature and
  unsigned transactions anchor nothing; a signature naming no chain anchors
  nothing; the calldata is the top-level `data` field; the emitter is the
  log's `address`; a venue anchors in its own ruling transaction exactly
  when the judge's key sent it, and rulings a relayer, a party, or a
  company's proposal executes are anchored from the judge's own
  transactions; a verifier that could not read its basis has not scanned
  it; `senders` bounds the registry-form scan and filters no bare anchor;
  the existence bound is per chain; kits carry the chain id and the
  emitting address.
- Freeze and forks: the boundary precondition is over classes [E] and [C];
  a migrated ledger is audited under a basis bounded at the migration,
  since anchors carry no spec namespace.

Proposals declined, with the reason: a `toHash` in the basis (the unread
range rule covers the case and the twin's basis stays shared); `codeHash`
in `registries` (a basis names addresses, and the seat's claim is carried
by the reader's choice of addresses and range); a report row for anchor
records the lineage trim discarded (the `EXCLUDED` rows already carry the
`judge` whose entries went, which is the same question); a `FOREIGN_SPEC`
row for a migrated seat's new anchors (the basis recipe answers it without
a row, the label being relative to the basis it travels with).

Findings that also hold of the twin's text and were settled there by the
frozen core alone are listed for the judge in the twin's record.

## Round 2: the same readers over the revised text

Four reviewers re-read the round-1 text with their round-1 reports in hand
(canonical form and signing; envelope and bodies; chain and audit;
anchoring, neutrality, and the freeze), a fifth gave a third opinion on the
corpus cases round 1 added, and the three independent implementations were
brought up to the revised text and re-measured. The reviewers filed 61
fresh findings, two of them blockers, and every one is folded below or
declined with its reason.

Rulings adopted into the text:

- Notation and canonical form: a `token` row of §6 tests, at step 12, that
  the value carries no U+0020, the one scalar value §3.5 admits in a string
  and a token refuses, so the token charset is a boundary of §6 and never a
  repeat of §3; `bool` is a named form; the two charsets are spelled in
  scalar values; U+FEFF has no standing as a mark; a raw C0 byte is a
  grammar failure at test 2 whose triggering byte is that byte, so test 2's
  earliest-byte rule still selects; test 3 ranges over each object's member
  sequence as the bytes write it, duplicates included, and tests 4 and 5
  over the parsed value; §2.2 names test 6 only for re-encodings the grammar
  admits; bytewise comparison of an address or a digest is over its hex
  spelling; the closing paragraph of §3.5 lists the raw-C0 exception.
- Envelope and bodies: the arity census names the basis and the report as
  closed and the anchor record as open; the known `kind` tables are part of
  the `subjectRef` row's form; `codeHash` in an `evm` subject is derived as
  §6.2 derives a venue's; a chain whose id is at or above 2^53 is outside
  `chainId` everywhere and outside every basis, and a family law reaching
  one defines a `kind` of its own; §6.3's venue sentence states the reader's
  basis conditions beside the lineage condition; §6.8 cites step 9 for the
  object test and describes `UNKNOWN_TYPE` as the list before striking;
  §6.10 is scoped to bodies and says a legal spelling is not by itself a
  legal body; `clause` is a non-empty skeleton string; §6.6's example kinds
  are named and never matched; §6.2's venues are consulted by a reader and
  never read by a basis.
- Chain and audit: `blockTimestamp` enters `ANCHORED` rows and no finding;
  `MISSING` is against the unavailable set as trimmed; `MISSING` and
  `ANCHORED` elements carry `blockNumber` and `sender`, so a transaction
  included in two blocks is two elements and a reader sees which lineage key
  anchored what; `UNPROVEN` and `VOID` rows carry `sender`; the
  reconciliation invariant names the unavailable set as the third place;
  the basis is a nested value; an `UNPROVEN` record of bytes in hand under
  any signature or none moves no label, which is §8.1's own principle; a
  record lacking one of the seven members gives no label; extra members on
  a record are permitted and unread; the basis's form and ordering rules
  are class [C] and the completeness rule alone is [X]; §7.3 defers the
  fork tie-break to §8.2; §8.6 no longer says "not input"; "trimmed" reads
  "undiscarded by §8.1" throughout; item 8 restates the collapse; the five
  finding names are the closed vocabulary of the `findings` list and the
  eight list names are lists; the 2^53 − 1 gloss reads `last` at the right
  instant; the report's member order is §3.4's; §10 says where a token
  reaches a report.
- Anchoring: a proof kit binds its two headers by `parentHash` and its
  transaction and receipt by trie index, so a kit assembled from real parts
  of two different facts establishes nothing; the block-0 kit omission is
  the form and never `UNPROVEN`; contract creations anchor nothing in either
  form; the EIP-7702 gloss names the designated account as the emitter; the
  containment rule's exposure is stated (every ABI argument sits at a word
  boundary, so a declared venue may echo any word the key passed it), and
  the producer obligation becomes a rule about which contracts a seat calls
  and a reader lists; a chain that answers "no such transaction" has
  answered and the scan stands; a scan failure produces no report at all,
  and the `NO_LABEL` object is the well-formedness test's output alone; a
  basis may carry two windows of one chain, disjoint, ordered by
  `(chainId, fromBlock)`, and touching only where their lists differ; the
  intro's venue conditions gain the fourth, which is the reader's; §11
  gains the anchoring bullet; §12.2 makes the corpus evidence of conformance
  and never its definition; §12.3's recipe bounds each chain at the reader's
  chosen last block and says what the narrower basis leaves in
  `UNANCHORED`.
- The reach rule. The corpus reader observed that every anchor case in the
  corpus supplied records under a basis whose `senders` and `bareTx` were
  empty, records no scan of that basis produces, and that an implementation
  which reads the basis for its form alone passes the whole corpus. §9.4's
  well-formedness test now requires every record to lie within the basis's
  reach, by a `bareTx` object naming its transaction or by a `chains`
  object of its chain whose range holds its block and whose `senders` hold
  its sender; a record outside both is no record of that scan, and the
  input has no label. The rule is closed, offline, and decided from the
  record and the basis alone; every corpus basis now reaches its records,
  and three cases witness the refusing side.
- The `DISCARDED` list. Round 1 declined a row for anchor records the
  lineage trim discarded, on the ground that `EXCLUDED` already carried the
  `judge` whose entries went. Round 2 showed the ground false: a seat that
  withholds a succession and every entry after it leaves nothing in
  `EXCLUDED`, and its successor's anchors vanish from the report with the
  label `COMPLETE`, so the one commitment §8.5 called unerasable was
  erasable by omission. The report now carries every discarded record with
  its seven members, a list bounded by the `senders` and `bareTx` the reader
  itself declared; a seat that withholds a succession buys rows it cannot
  erase in place of a label it cannot keep.

Proposals declined, with the reason: a proof kit or a `NO_KIT` token inside
`MISSING` rows (a report is a function of the four inputs, a kit is a
chain-facing object, and a member decided by neither would put an [X] fact
inside a [C] output; the `sender` now on every row is the datum a doubter
needs to re-scan); `root` and `basis` inside the `NO_LABEL` object (the
distinction it was meant to draw, between a refused input and a failed
scan, is now drawn by the scan failure producing no output at all); a
migration key that no `galeed/1` succession names (the succession's `to` is
the whole of what this law says about a migration, and the recipe is
answered by bounding the basis).

Harness: every number anywhere in the audit input file is an integer of
§3.1's universe; the `pile` prefix is the two bytes `0x`; a misuse
diagnostic's wording is the implementation's own and `compare.py` reads
only the exit code and stdout; a container opening at depth 129 makes the
file unreadable, so no reader needs an unbounded stack; a candidate that
cannot hold an input refuses it under §11 with exit code 2.

Implementations: all three were brought up to the round-1 text before any
of this round's rulings, and re-measured against it. Rust: 7315 comparisons,
zero divergences, zero prediction disagreements, and 3900 fresh fuzz
samples across five drivers with none; its one live class, a number outside
§3.1's universe in a member the audit reader ignores, was decided for it by
the harness sentence and is now enforced by the criterion and witnessed by
three corpus cases. Python (a second, independently written Python):
7315 comparisons, zero divergences, 720 audit fuzz inputs and 2786 entry
fuzz invocations with none; its one class, `E_DEPTH` at a bracket the
grammar refuses, was decided against it by the sentence naming the
container that opens, and §3.5 now says why that tie never arises.
Node (BigInt crypto, no dependency): 7315 comparisons, zero divergences,
and 13,611 further differential invocations with two divergences in one
class, the same numbers-outside-the-universe class Rust met, decided for it
the same way; its own two bugs (a recursive reader a 5000-deep unread
member could overflow, and a non-hex key that threw) were fixed by it, and
the first of them is why the audit input file now carries §3.5's depth
bound. The round also folded the implementers' open points: the pile
prefix is the two bytes `0x`, a lone surrogate escape is refused by the
reader, the misuse diagnostic is outside the contract, and `compare.py`
reads only the exit code and stdout.

Corpus: seed 1 now carries 3521 canon cases, 26 signing cases, and 320 audit
inputs; every closed boundary the round added (the token's U+0020 edge on
every `token` row, the two-window basis on all five sides, the absent record
member, the `DISCARDED` list, an `UNPROVEN` record of excluded or malformed
bytes, a number outside the universe in an ignored member, the depth bound,
a lone surrogate escape, and the sixteen sides the corpus reader listed as
unwitnessed, `keybinding` as a known type and a lone succession by a retired
key among them, both formerly witnessed by the random ledgers alone) is
witnessed on both sides, and the generator's predictions agree with the
criterion on every case.

## Round 3: seven readers, one of them fresh, and three implementations re-measured

The four section readers and the corpus reader re-read the round-2 text
with their round-2 reports in hand; the twin-diff reader walked both texts
again after two rounds of galeed revision; a seventh reader with no prior
report read the text as an engineer shipping an implementation from it
alone, keeping a decision log of every choice the text forced and running
their own signer, built from the text, against the criterion. The three
independent implementations were brought up to the round-2 text and
re-measured. Every round-2 finding is settled by a quoted sentence; the
readers filed no blocker, and the fresh reader's log closed 119 of its 128
decisions with a quoted sentence. Every open item is folded below or
declined with its reason.

Implementations: Rust, Python, and Node each reach zero divergences and
zero prediction disagreements over the whole corpus, with 6367, 4303, and
10,973 further differential invocations beyond it. Rust met no divergence
class at all. Python met one, a domain literal above U+007F that the
criterion crashed on with an exit code the contract does not know, decided
for Python; Node met three, all on the command line and none on a ledger
(an argument beyond a command's list, the same domain literal, and a
private key carrying whitespace), the first decided for the criterion and
the other two for Node. The contract now fixes all three.

Rulings adopted into the text:

- Canonical form and signing: §3.5's tie-break order says why `E_DEPTH` and
  a surrogate escape never tie, the sentence round 2 recorded and did not
  land; the raw-C0 sentence yields to test 1's whole-length precedence; §1
  names an uppercase or absent prefix among the hex failures; the value
  charset is stated over string values; the rule-classes aside names the
  token a surrogate pair earns.
- Bodies: §6.9 says what an extra member's meaning never supplies, and that
  identity is total, so twins differing only in an extra member equivocate;
  §6.3's atomic-anchor sentence carries every condition of §9.1, §9.3, and
  §9.4 that decides whether the record counts; `clause`'s gloss names
  `E_JSON` for a raw C0 byte; the arity census reaches `anchors` elements
  and the `NO_LABEL` object; §6.10 covers prose and skeleton strings; §6.2
  names its three fields and tells a reader to list the venues whose
  emitting paths it has read; the unknown-kind test is two tests; the
  relation sentence relates a presence to a value; `false` is of
  non-numeric shape.
- Chain and audit: §7.2 and §7.3 state the link and authority relations
  over ledger entries, and an excluded entry satisfies no link; §7.4's
  gloss describes the set the fixpoint builds; §8.1's two discard
  conditions are a union; §8.1's closing sentence says what `DISCARDED`
  buys and what it does not, a row under every basis that reached the
  withheld key and silence under every basis that did not, with no label
  turning on it; §8.2's visit sentences are scoped to its own findings;
  §7.6 says what §9.4 reads `blockTimestamp` for; §1 says `blockTimestamp`
  enters `DISCARDED` rows; item 3's opening names the three findings that
  carry one `seq` argument; `int` sort keys compare numerically.
- Anchoring: adjacency is defined (the earlier object's `toBlock` plus 1
  being the later's `fromBlock`), which four readers and all three
  implementations had inferred and none could quote; the reach rule reads
  one `chains` object, ignores `registries`, and says what it does not
  vouch for; §9.1's registry clause is stated per `chains` object, so a
  window's registries are declared for that window alone; §9.4's
  byte-equal-bases guarantee names the block that includes each `bareTx`
  transaction, and says a `bareTx` object records no depth; a kit supplies
  no record to any anchor set and convinces its recipient of an anchor and
  its verdict, so no outside party picks a seat's label by choosing which
  parts of a kit to hand over; a kit whose account proofs show code
  establishes a `VOID` anchor; a bare-form kit names the hash it claims;
  the intro speaks of a lineage key and of the two arrays a reader names;
  §12.1 says which boundaries the precondition covers, those the corpus
  can witness on the surface §12.2 compares, and that §9.2's forms are
  class [C] whatever the mark on §9.2; the restated basis rules inside
  §9.4 carry their [C] mark.

Harness: `canon`'s hex is lowercase; `sign` refuses a non-object preimage,
takes a present `domain` as given (the empty string included, as UTF-8),
refuses one carrying a line feed, and reads `<privkey-hex>` as sixty-four
digits of either case with or without `0x` naming a scalar in [1, n − 1];
an argument beyond a command's list is misuse and no command exits with a
code but 0 and 2; the `anchors` objects are open and the basis objects
closed; `unavailable` transports a set; a byte order mark makes the audit
file unreadable; a root that is not an object gives no label; no corpus
file exceeds sixteen mebibytes and a candidate refuses nothing smaller; the
no-label list names the reach rule and the absent record member.

Proposals declined, with the reason: a size floor inside the law (the
floor is the measuring contract's, since §11 leaves size to storage and
transport and §12.1 is over inputs a verifier accepted); making the
`DISCARDED` list move the label (a reader names the addresses it scans, so
a stranger's anchor at a declared registry would then charge the seat,
which is the manufacture path the lineage trim exists to refuse); a
non-empty `registries` for the reach rule's second route (it would refuse
a basis that scans bare anchors alone on a chain it names, and the rule
claims only that a record could have come from the declared scan).

Corpus: seed 1 now carries 3521 canon cases, 26 signing cases, and 384 audit
inputs. The corpus reader listed twenty-three sides the corpus had never
decided, the trim order of §8.1 and the sort keys of seven lists among
them, and each has its case; the two cases the reach rule had stopped
isolating carry bases that reach their records; the case that stated the
repealed one-object rule now witnesses windows one block apart; the notes
that cited superseded item numbers or a repealed rule are corrected; the
readers' own inputs (a `prev` naming an excluded entry, a lineage extended
by a succession that moved nothing, twins differing in an extra member, a
record whose block and sender fall in different windows, a byte order
mark, a root that is not an object) are cases. The criterion against
itself and the generator's predictions over the whole corpus: zero
divergences, zero prediction disagreements; branch arms 627, unwitnessed
34, the round-2 classes plus the misuse exits of `sign`.

Findings that hold of the twin's frozen text are filed in the twin's
record for the judge (`docs/zikaron-v1-review.md`, the section on the
galeed twin-diff).

## Round 4: the same ten seats over the round-3 text

The seven readers and the three implementations were resumed in their own
contexts and put to the round-3 text. Every round-3 finding is settled by a
quoted sentence; the fresh reader reports that every predicate of classes
[E] and [C] is now decided by a sentence it can quote and that it could
construct no input on which a frozen output admits two answers; the
twin-diff reader reports no drift in either direction and confirms the
judge's list, which is refiled in full with its repairs and seven further
findings; the corpus reader reports zero disagreements on every case and
that every ordering component of every list of §8.7 now decides in some
case. The implementations reach zero divergences and zero prediction
disagreements over the whole corpus (7452 comparisons each) with 5672,
12,433, and 4419 further differential invocations, the law changes of
round 3 costing the Rust and Node audit code nothing; the divergence
classes met are all on the command line (the private key's `0X` prefix, a
domain literal that is not UTF-8) and two implementer bugs the
sixteen-mebibyte sentence made reachable (a backtracking regular
expression, a quadratic pair scan), both fixed by their authors.

One blocker was filed and is closed: §5.7 named RFC 6979 and low-s without
naming the HMAC's hash or what a producer does when the first nonce yields
a high `s`, so two conforming tools could sign one position to two entries
and a seat using both would equivocate against itself. §5.7 now fixes
HMAC-SHA256 over the 32-byte digest and low-s by negation with `v`
flipped, and the harness says the same.

Rulings adopted into the text: §9.1's venue sentence and the intro speak of
a lineage key where they said the judge's key, which was the one site left
where a retired lineage key's ruling transaction anchored for one reader
and not another; §7.3's first bullet says ledger entry; the glosses that
called the lineage the keys that held the seat now say lineage key, since
§7.4's fixpoint is wider; §12.1's compared surface names the `NO_LABEL`
object, without which every refusing side of §9.4 would have entered no
precondition; the reach rule states what it refuses in its own terms; the
intro names the one array a venue's address goes in; §6.4's `clause` gloss
names the three tokens §3.5's order can reach; §6.2 defers to §6.3's full
conditions; the §6 preamble states the premise of the token shortcut, that
no tested `token` or `skeleton string` row lies inside a prose subtree;
items 4, 5, and 7 name their string keys as the preamble promised.

Harness: a `domain` literal is signed only where it is ASCII and carries no
line feed, the shape §5.6 gives every literal of this family, so the
criterion no longer meets an exit code the contract does not know; the
private key's prefix is admitted in either case, that argument being a
transport spelling; the sixteen-mebibyte bound reads "sixteen mebibytes or
less" and the far side is the candidate's own, a refusal above it being
exit 2 that `compare.py` never exercises; the no-label parenthesis states
the dedup rule the right way round.

Corpus: seed 1 now carries 3522 canon cases, 26 signing cases, and 455
audit inputs. Every `int` sort key of the report now decides against a
decimal-string order somewhere (chains 2 and 10, blocks 9 and 10, `seq` 9
and 10), where before one pair of `DISCARDED` rows was the only witness
and a string-sorting implementation passed 382 of 384; `unavailable` with
a repeated element, the empty prose string by hand, an uppercase prefix on
a root and on a pile element, a case-differing pair of unknown types, and
the remaining per-member arms of the basis, the record, and the reader are
witnessed. The criterion against itself and the generator's predictions:
zero divergences, zero prediction disagreements; branch arms 627,
unwitnessed 34, the classes of round 3.

## Round 5: the same ten seats over the round-4 text

Every round-4 finding is settled by a quoted sentence. The signing blocker
is verified closed three ways: the canonical-form reader re-implemented
§5.7 from its words and reproduced the criterion's digest, presignature,
and signature on every preimage; the corpus reader recomputed all 26
signing cases from their keys with the negation branch firing in 14; the
fresh reader ran four rival signers over 520 samples, of which the text's
reading matched the criterion on all 520, redrawing a nonce on 274, and
another HMAC on none. The readers filed no blocker and no major; the fresh
reader reports no open item across three readings and some 740 fixtures,
the canonical-form reader nothing at all in its section, the twin-diff
reader no drift in either direction, and the corpus reader zero
disagreements with every ordering component of every list decided. The
three implementations reach zero divergences over the whole corpus (7525
comparisons each) and, for the first round, no divergence class at all,
with 5888, 16,171, and 4438 further differential invocations; the round-4
text cost none of them a line of audit or entry code.

Rulings adopted into the text, all glosses and claims and none a
predicate: §5.7 says that RFC 6979's own reduction and rejection apply and
that a candidate whose `r` is not the x-coordinate itself is rejected, so
`v` is always 27 or 28; §6.4's `clause` gloss names a scalar value however
spelled and a surrogate escape; §7.4's gloss names the root among the
lineage; §8.5 says how a seat clears a row over a stranger's bytes, by
admitting that signer for good, the third and last sentence of that family
the review corrected; §9.4 says its own `int` keys compare numerically;
§9.6's registry-form test reads the claimed hash against the log's topic
2, so a kit built from genuine parts cannot claim a word no log carried;
§11's size carve-out names §12.2; §12.1's corpus parenthetical names the
`NO_LABEL` object and says a rule with no reachable failing side states no
boundary.

Harness: a refusal above the sixteen-mebibyte bound takes misuse's exit
code and is no fault; a `<path>` argument is handed to the file system as
delivered.

Corpus: seed 1 now carries 3524 canon cases, 26 signing cases, and 475
audit inputs: the basis's own `int` keys against a decimal order on both
sides, `basis` that is not an object, an `anchors` element that is not an
object, the three absent-member records under a basis that reaches them,
and the decoded-key order of §3.4 item 5, where a quote's canonical
spelling begins with a backslash. The criterion against itself and the
predictions: zero divergences, zero prediction disagreements; branch arms
627, unwitnessed 34, unchanged.

Two further findings on the twin's frozen text are appended to its record:
its §5.7 leaves the HMAC and the high-`s` rule open, and four of its
sentences say "every key that has held the seat" where the rule is every
key in the lineage.

## Round 6: confirmation

The same ten seats read the round-5 text. Every round-5 item is settled
by a quoted sentence. The canonical-form reader reports nothing open in
its section and reproduced the criterion's signatures a fourth time from
§5.7's words; the envelope reader reports nothing in §4 or §6 it can state
as a finding, §4 unchanged for four rounds; the chain reader can construct
no input on which two readers or a reader and the criterion part on a
frozen output; the anchoring reader files nothing and could not falsify
neutrality toward meaning in six rounds; the twin-diff reader finds no
drift in either direction; the corpus reader finds zero disagreements and
one double-refused case to isolate; the fresh reader, across four readings
and some 760 fixtures, finds no decision a colleague could make
differently. The three implementations reach zero divergences over the
whole corpus (7549 comparisons each) and no divergence class for the
second round running, with 5880, 16,210, and 4447 further invocations;
two of them removed a recovery-id bit from their signers under §5.7's new
clause, a change no reachable input can observe and which stops a signer
emitting bytes its own verifier refuses.

Folded: §7.5 says lineage key, the last sentence of that family; §5.7 is
reordered so the reduction clause sits beside the input it governs;
`blockNumber` as a string is witnessed under a basis that reaches the
record. The twin's list gains its §8.5 clearing finding and a rider on
boundaries with no failing side, and stands at fifty bullets. Seed 1
carries 3524 canon cases, 26 signing cases, and 481 audit inputs; the
criterion against itself and the predictions: zero divergences; branch
arms 627, unwitnessed 34, unchanged.

What remains open is recorded by name and decides no output: drafting
notes the readers carry for wording, two rules of §5.7 that sit about
2^-127 from any producible input and are settled as prose outside §12.1's
measurement, and the size bound's far side, which the contract leaves to
the candidate. The text review of `galeed/1` closes here; what follows is
the fuzz campaign of §12.1 and the chain-facing fixtures, neither a
reading of the text.

## Round 7: the twin's recast read back into this text

On 2026-09-05 the twin law `zikaron/1` was recast from the round-6 galeed
text, read by ten seats over four rounds, and frozen (its §12.5 names
`0xbecf…32fc`). Its twin-diff seat walked the two texts beside each other in
every round and filed, for this record, each shared-rule sentence the recast
had improved and the galeed text still carried in the looser form: eighteen
after the twin's round 3, twenty with the twin's round 4, one of them the
corrected form of a clause the twin itself had overreached. The judge ruled
on 2026-09-05 that everything in `galeed/1` below the twin's standard be
brought to it. This round folds the list and rebuilds the instruments beside
the text to the twin's shape. No criterion changed: every folded sentence
states what `impl-py/` already answered, and the corpus witnesses each one.

**The text, twenty-six folds.** The rule-classes bullet for [C] names the
basis among the audit inputs, and the offline-verification sentence reads
"under a basis declaring no chain"; §2.2's re-encoding clause names the
surrogate-pair case and cites §3.5 where it cited RFC 8259; §5.4 says the
group order lies below the field prime, so no reduction precedes the curve
equation; §5.6 says a message has one shape and a length its literal fixes,
which its own §5.3 and closing clause presupposed; §7.5 says a succession
names a key that holds no seat under the twin law, and that a `zikaron/1`
genesis fails §4.3 the same way and merges no entries; §8.1 says byte-identical
copies collapse whether or not they are entries; §8.7's lead counts fifteen
members among fourteen contents, item 3 says why the four sort keys separate
every finding, and label rule 2 says the whole pile, malformed and excluded
bytes included, answers its clause; §9.1's closing list separates venue
shapes from sender shapes, a transaction sent by anyone but a lineage key
putting no hash into the reconciliation whatever venue it reached, §8.1
discarding its record and item 13 carrying it; §9.3's remedy names a chain
the authorization does not reach, a second key of the lineage at the cost of
the pair of successions §6.6 and §7.5 make lawful, and says a re-anchor buys
only the later bound; §9.4 orders `chains` and `bareTx` strictly, states the
adjacency clause in two clauses, says a tie is separately refused by the
array's own rule, asks one record per distinct 32-byte word of a bare anchor
since two equal words key to one record, and carries **[X]** and **[C]** at
the byte-equal-bases guarantee and the sentence after it, so that §12.1's
boundary list reads the passage as the twin's does; §9.5 says the existence
bound reaches every digest a reachable entry names, on the terms of the
function its naming document states, this law fixing `sha256` for `prev`
and every `entry_id` a body names and no other field; §12.4 says a key is a
seat under one law and never both, and where the twin's `entry_id` lands in
this ledger's report.

**The harness, six folds.** Misuse is a path the command cannot read, absent
or otherwise, in both places it is stated; the `sign` domain is any literal
whose bytes lie below 0x80 and carry no line feed, "any literal outside that
shape" being misuse, and the command reads no member of the file; the `pile`
bullet says the prefix is the two lowercase bytes `0x`, the empty byte
string is written `0x`, and the case rule reaches the digits alone; the
`anchors` array transports a set; the reader's string rule reaches member
names; and `sign` computes §5.1 through §5.5, since the `signer` it writes
is §5.5's address.

**The corpus.** Fifteen witnesses the twin's seats had isolated and this
corpus lacked are carried over, three signing cases and twelve audit inputs:
a literal no domain of this family spells, a tab inside a domain, and 0x7F
inside a domain, each signed as given; the basis in a transport member order
other than canonical, an ignored sixth member, an ignored member at
2^53 − 1, invalid UTF-8 inside an ignored string, a stranger's succession
extending nothing, `UNKNOWN_TYPE` sorted by `seq` before type, a
`blockTimestamp` string under a basis that reaches the record, an `ANCHORED`
row and a `MISSING` row each built from undiscarded records beside the
`DISCARDED` row, a four-way fork whose six `EQUIVOCATION`s sort by both
ids, and label rule 2 over an excluded entry and over malformed bytes.
`A_raw` predicts a label where the transport spelling is the point. Seed 1
carries 3524 canon cases, 29 signing cases, and 503 audit inputs; the
criterion against itself and the predictions: zero divergences, zero
prediction disagreements. Branch arms 627, unwitnessed 34, and the
thirty-four are the same list under seeds 1 to 4; `BOUNDARY-AUDIT.md`
beside the corpus classifies them and is the working instrument §12.1 asks
for.

**The chain-facing corpus.** `galeed-core/` now holds what the twin holds:
the GaleedRegistry pinned to its codeHash (the source `galeed-desk-v2`
carries, byte for byte, `0x8bd3…ae1b` over 599 runtime bytes), and
fifty-six fixtures replayed by an independent scanner,
`galeed-conformance/scan-py/scan_replay.py`, which recovers every sender
from the transaction's own signature, tests §9.4's ordering and uniqueness
rules, keys records on `(chainId, blockNumber, tx, hash)`, and refuses
creations and signature-less transactions in both forms. Eighteen fixtures
are the twin's recordings of the same surface carried over with the twin's
basis member removed, since the two laws read one log shape and one bare
form by the same sentences; thirty-eight were recorded against anvil with
the GaleedRegistry or written by hand and signed with test keys, by
`scan-py/scenarios.py`. The scanner replays all fifty-six byte for byte;
its 337 branch arms leave 74 unwitnessed, every one in the classes the
boundary audit names (harness misuse, arms the law makes unreachable, a
node answering outside the JSON-RPC forms, logs a conforming node's filter
never returns, tracing artefacts).

What follows is what the twin was given before its freeze: ten seats over
the folded text, seven readers and three independent implementations
re-measured, each implementation at or above one hundred thousand fuzz
comparisons, repeated until every seat reports nothing open and the
implementations show zero divergences and no divergence class.

## Round 8: ten seats over the round-7 text

Seven readers (canonical form and signing; envelope and bodies; chain and
audit; anchoring, neutrality and the freeze; the twin diff; the corpus third
opinion; a fresh implementer) and the three independent implementations of
rounds 3 to 6, in Rust, Node, and Python, each brought to the round-7 text
from the text alone. No seat found a blocker or a major; no input was named
on which two readers, or a reader and the criterion, part on a frozen
output. What the round produced is folded in one pass.

**Two moderates, both prose that carries no predicate.** The preamble's
anchoring paragraph made `bareTx` the only route to a ruling of a venue that
never heard of this grammar, where §9.1 and §9.4 keep the registry route
open and `galeed-core/` ships that registry; it now names both routes, the
registry a reader reaches through `registries` and the self-directed
transaction it reaches through `bareTx`. §9.5 said this law fixes the
function of no field beyond `prev` and the `entry_id`s, which §6.2
contradicts for `codeHash`; it now fixes `sha256` for a `hash` subject's
`sha256` and `keccak256` for a `codeHash` in a `venues` element and an `evm`
subject alike, and the rest stays the naming document's.

**Minors and drafting notes, folded where they name a sentence.** §6's lead
enumerates the seven type names it relied on; §6.10's closing clause names
every way a legal spelling is still no legal body (`venues` and `evidence`
elements, the known `kind`s, `clause`'s non-emptiness, the `category` and
`clause` relation); the shortcut sentence names `subjectRef` as the one path
key; the rule-classes paragraph counts §5.7 among the unmarked passages;
§6's lead says "judge" where one sentence had said "author" since round 1;
§7.4's gloss says the lineage decides which entries are ledger entries, not
which are input, since an excluded entry is an input in every way §8 uses
the word and this round's own label rule 2 gloss says so; §8.3's list of
§8.7's list names reaches `UNPROVEN` and `VOID`; the harness says the
duplicate-name test is decided after escape decoding, that exit code 2 covers
every outcome with no JSON answer, that the `sign` domain is tested on its
bytes as delivered and a decoding runtime refuses the same arguments, that
every path the corpus names is valid UTF-8, and that every form of the audit
input is decided on the decoded string; five continuation lines and one
multi-space run are rewrapped. Two drafting notes were closed without a
change: the harness's "which is the shape §5.6 gives" appositive, and §1's
general phrasing of the `skeleton string` row.

**The corpus.** The third-opinion seat rebuilt the audit from the text and
agreed with the criterion on all 7,580 byte-for-byte comparisons and with
every predicted field, then named three sides no case isolated: a bracket the
grammar refuses at the position where a 129th container would open (`E_JSON`,
never `E_DEPTH`), a value-charset fault at an earlier byte than a key-charset
fault (`E_KEY_CHARSET`), and the audit reader's RFC 8259 string grammar (a
raw tab inside an ignored member's string is unreadable; a `\u0000` escape
there is read). Four cases carry them, and seed 1 stands at 3526 canon
cases, 29 signing cases, and 505 audit inputs; the criterion against itself
and the predictions: zero divergences; branch arms 627, unwitnessed 34,
unchanged, and `BOUNDARY-AUDIT.md` now says that a boundary a criterion
decides without a branch is invisible to its measure, which is why the
hand-built cases exist.

**Implementations.** Rust: 7,580 corpus comparisons and 112,200 fuzz
comparisons over eleven seeds, zero divergences, zero panics, hangs or
nondeterministic answers; six revisions, each a paraphrase brought to the
folded sentence, none changing an answer. Node: 7,580 and 108,003 over six
seeds (116,230 comparisons in all), zero divergences; one predicate
respelled (`chains` strictly ascending, unobservable as the text says).
Python: 7,580 and 104,654, zero divergences; one comparison operator. No
divergence class was met by any of the three. The criterion did not change.
A second round reads the folded text.

## Round 9: the same ten seats over the round-8 text

No seat found a blocker, a major, or a moderate; no input was named on which
two readers, or a reader and the criterion, part on a frozen output. Every
round-8 fold was found present and consistent with its neighbours, and the
twin-diff seat's mechanical diff accounts for every hunk between this text
and the frozen twin, no shared rule stated two ways. What the round produced
is wording and corpus, folded in one pass.

**Minors.** The `sign` domain clause round 8 added gave a reason that covered
one half of the shape (four seats met it on the same input, `a`, a line
feed, `b`); it now says a line feed decodes to a line feed and every other
argument outside the shape carries a byte at or above 0x80 however decoded.
The preamble's registry route named `registries` and left out that §9.4
reads the sending key from the same `chains` object's `senders`; it now
names both, and says the bare route is reached whatever key sent it. The
harness stated two clauses that govern every command under `audit` alone;
the head paragraph now carries the sixteen-mebibyte acceptance obligation
and the `<path>` rule for every command, and `audit` keeps the corpus bound.
The decoded-forms sentence now says a member name is likewise the decoded
name, so an escape-spelled `root` is the required member and an
escape-spelled `bareTx` is no member beyond the basis's list; the `audit`
paragraph's misuse restatement names the argument beyond a command's list.

**Drafting notes folded.** §6.10's closing clause names that a `subjectRef`
requires its `kind`; §9.4's completeness rule gives the registry half the
collapse clause the bare half had (one record per distinct hash such logs of
one transaction carry); §8.2 says `seq` compares numerically in the walk's
order; the rule-classes paragraph says §5.4 and §5.5 are the predicates the
first four feed and that `token`'s upper edge is one case of a half with no
failing side; §7.4's gloss cites §8.1 once; "arguments it did not author"
reads "did not choose". Left as they stand, each verbatim in the frozen twin
and each closed by a sentence nearby: §9.1's categorical "reached through a
batcher" beside its three conditions, §9.3's "until the designator is gone"
against the two-boundary rule, §11's `FOREIGN` clause, §8.3 naming the named
lists and leaving the unavailable set to item 10.

**The corpus.** Seven witnesses for sides no case isolated, all decided by
the text and answered so by the criterion: `E_PREV` before `E_PREV_SEQ` at
§4.3 step 8 with its control, `E_SIG_V` before `E_SIG_RANGE` at step 13, a
`pile` element and a `verdict` spelled with escapes (each report byte-equal
to its plain spelling's), a duplicate member name spelled with an escape
(unreadable), and a required member name spelled with an escape (read).
Seed 1 stands at 3529 canon cases, 29 signing cases, and 509 audit inputs;
the criterion against itself and the predictions: zero divergences; branch
arms 627, unwitnessed 34, unchanged; the boundary audit's table now heads
its count `comparisons` and its Reading names the decision orders of §4.3
step 8 and §5.4 among the hand-built cases.

**Implementations.** Rust: 7,586 corpus comparisons and 61,200 fresh fuzz
comparisons (189,153 in all over two rounds), zero divergences; a panic now
exits 2 with empty stdout, which the widened exit-code clause requires, and
six comments brought to the folded sentences. Node: 7,586 and 64,529
(180,759 in all), zero divergences, no predicate changed. Python: 7,586 and
77,049 (189,283 in all), zero divergences, one predicate respelled to the
decoded string's bytes. No divergence class was met by any of the three; the
criterion did not change. A third round reads the folded text.

## Round 10: the same ten seats over the round-9 text

No seat found a blocker, a major, or a moderate, and no reader named an input
on which two readings of the text, or a reading and the criterion, part on a
frozen output; four of the seven readers report nothing open at all. The
twin-diff seat's mechanical diff stands at twenty-one law hunks and three
harness hunks, every one the seat's own nature or a clause this text now
states ahead of the frozen twin, and it lists twelve findings for the twin's
record. What the round produced is wording and corpus, folded in one pass.

**Two minors, both wording.** The harness's command-wide clause said a
candidate "accepts" every input of sixteen mebibytes or less, a word the
same file uses for `check`'s outcome and the law for §3.5's; it now says no
candidate refuses such an input for its size, which is what the clause
meant and what a `sign` preimage that is no object, still misuse at any
size, requires. The preamble's "fourth condition" sentence stated the
reader's declaration as the emitting address alone where the sentence
below it, folded in round 9, names the sending key as well; both now name
the address in `registries`, the key in the same object's `senders`, and a
range holding the block.

**Drafting notes folded.** The harness head no longer points at `audit` for
a bound the head itself states, and its stderr sentence speaks of an exit 2
where it spoke of a misuse exit; §6.10's closing clause is set off in four
clauses by semicolons; §3.3's sentence on U+FEFF says the byte sequence
fails test 2 at every structural position, the first three bytes among them,
where it had said "only as the first three bytes"; §6.4's `clause` gloss
says a scalar above U+FFFF is spelled by a surrogate pair and named
`E_JSON` by test 2 where it had said "however spelled". Left as they stand,
each closed by a sentence nearby: §8.2's "bytewise" without a direction
(§1 defines the order directionally), §9.4's registry collapse clause read
against a transaction included in two blocks (§9.2 and the record key
settle it), the harness's bound and misuse list each stated in two places.

**The corpus.** Nine further witnesses for sides no case isolated, each
decided by the text: `E_SEQ` before a malformed `prev` (§4.3 steps 7 and 8),
a malformed `prev` before a body that is no object (steps 8 and 9), the
inclusive range of a `chains` window at both edges and one block beyond
each, a basis member spelled with an escape, and the `subjectRef` row's
clauses on the `resignation` side (seven cases), where the corpus had
witnessed them under `judgment` alone. Seed 1 stands at 3538 canon cases,
29 signing cases, and 518 audit inputs; the criterion against itself and
the predictions: zero divergences; branch arms 627, unwitnessed 34,
unchanged; the boundary audit's grammar-state paragraph counts its cases.

**Implementations.** Rust: 7,596 corpus comparisons and 40,882 fresh fuzz
comparisons (237,805 in all over three rounds), zero divergences; the folds
moved comments and nothing else. Node: 7,596 and 46,079 (226,838 in all),
zero divergences, no predicate changed; the seat rebuilt its own
line-feed witnesses after finding a shell had eaten the byte in round 9,
and both sides still agree. Python: 7,596 and 88,351 (277,634 in all),
zero divergences, no predicate changed. No divergence class was met by any
of the three in three rounds; the criterion did not change. A fourth round
reads the folded text.

## Round 11: closure

The same ten seats read the round-10 text, and the round closes the review.
No seat found a blocker, a major, or a moderate; no reader named an input on
which two readings of the text, or a reading and the criterion, part on a
frozen output; three readers (the chain and audit seat, the anchoring seat,
the twin diff) report nothing open at all, and the twin-diff seat's
mechanical diff accounts for every one of its twenty-two law hunks and three
harness hunks. What the round produced is wording and corpus, folded in one
pass.

**Wording.** §3.1's "a position at which the grammar expects a value" left
the position after an array's `[` undecided, where `]` is admissible too, so
`[.]` could read `E_NUMBER` or `E_JSON`; the sentence now says the grammar
admits a value there and the `]` takes nothing from it, and the corpus
carries `[.]` with its control. §6.4's `clause` gloss names the
two-character escapes among the spellings `E_VALUE_CHARSET` reaches, names
the surrogate pair under `E_JSON`, and promises the first charset fault
where it had promised the first fault of any kind. §3.5's closing gloss
names `E_DEPTH` among test 2's preemptions and hedges its test-6 sentence on
no earlier fault; the two U+FEFF sentences say the bytes fail test 2 at any
position outside a string where test 1 has not already named `E_UTF8`, and
§10's `E_JSON` row says the same. The preamble's fourth condition names the
sending key in its consequence as in its rule. The harness says the
below-0x80 bound on a domain literal is its own requirement and §5.6 binds a
literal only to carry no line feed and to be distinct. Left as they stand,
each verbatim in the frozen twin and each closed by a sentence nearby: the
[C] class definition's parenthesis omitting the root, §11's non-resolution
list omitting `codeHash`, the harness's bound stated in two places.

**The corpus, one construction.** The third-opinion seat found nine sides of
§6's row tables that no case witnessed, all under `resignation` or in the
`evm` kind, and named the class: a candidate applying the kind tables under
`judgment` and half of them under `resignation` passed every file. The
generator now builds one case per type, row and side from the row tables
themselves, seventy-six cases, as the §3.5 templates cover grammar states
by construction; with the two §3.1 cases, seed 1 stands at 3616 canon
cases, 29 signing cases, and 518 audit inputs. The criterion against itself
and the predictions: zero divergences, zero prediction disagreements;
branch arms 627, unwitnessed 34, unchanged.

**Implementations.** Rust: 7,623 corpus comparisons and 28,281 fresh fuzz
comparisons (274,179 in all over four rounds), zero divergences, the folds
moving comments alone. Node: 7,623 and 41,302 (268,140 in all), zero
divergences, no predicate changed. Python: 7,623 and 71,647 (349,281 in
all), zero divergences, no predicate changed. Every implementation answers
a file of exactly sixteen mebibytes on every command. No divergence class
was met by any of the three in any of the four rounds; the criterion did
not change.

**For the twin's record.** Sixteen findings on the frozen `zikaron/1` text
and its harness, none moving an answer of its core: the harness's "exit
code 2 only for harness misuse" beside two sentences of its own that give
exit 2 to other outcomes; its duplicate-name test unqualified by escape
decoding and no sentence deciding the audit input's forms or member names
on the decoded string; the bound and path rule stated under `audit` alone;
the `sign` domain untested on delivered bytes; in the law, §5.7 absent from
the rule-classes list, §7.4's "input at all", §8.2's unstated `seq` order,
§8.3's two unnamed lists, §9.4's registry half without a collapse clause,
§3.3's "only as the first three bytes", the preamble's reader declaration
naming the address alone, "is the case". They wait for that law's next
opening; the twin-diff seat's report carries each with its replacement.

**The preconditions of §12.1, as they stand.** Three implementations
written from the text alone, in Rust, Node, and Python, agree with the
criterion on every input of the corpus (3616 canon cases, 29 signing cases,
518 audit inputs, every compared member of every command's output) and
across fuzz campaigns of 274,179, 268,140, and 349,281 comparisons, with
zero panics, zero hangs, zero nondeterministic answers, and zero wrong
accepts; every closed boundary of classes [E] and [C] the seats could name
is witnessed on both sides by a corpus input, the thirty-four unwitnessed
branch arms are the same list under seeds 1 to 4 and none decides an output,
and the boundary list stands in `BOUNDARY-AUDIT.md` beside the corpus as
the working instrument. The chain-facing corpus of fifty-six recordings is
replayed byte for byte by an independent scanner. The criterion `impl-py/`
has not moved since round 4 of this record; its release digest is

    0xa611535d05739deb80739f23064ba372ac2dc1f5483f7a86e2296590aea505f7

computed by `galeed-conformance/criterion-digest.sh` over the five files of
`impl-py/`. Under the judge's ruling of 2026-09-05 that `galeed/1` be
brought to the twin's standard, §12.5 names it on 2026-09-06, and the core
binds.

## Round 12: the carried record

**Why the text moved after its naming.** A judge sitting before a venue
that anchors the ruling in the ruling transaction could rule on chain,
keep the judgment's bytes, delete them, fill the position with another
entry, and stand `COMPLETE` under an audit of the ledger the judge
published, for two reasons the text left open: the ruling transaction
carried the `entry_id` and never the bytes, and a per-case venue standard
(one instance per case, deployed after the judge's basis was published)
had no address a basis could list. The judge ruled that the text be
amended in place during the development period and the core re-named by
the same act of §12.5. What changed: §9.1 gained a third form, the
carried registry form (`Anchored(address indexed sender, bytes32 indexed
hash, bytes entry)`, the entry bytes ABI-encoded in the data, an anchor
whether or not the data carries the bytes); §9.2 gained the eighth
member `entry`, present where the data carried bytes whose `sha256` is
the hash; §8.1 reads every record's `entry` into the pile, whatever its
sender and verdict; §8.3 and §8.4 gained the sixth hard finding,
`CARRIED_MALFORMED(seq, token, entry_id)`, recorded once per byte string
carried by a counted record of a lineage key that fails §4.3 or passes it
under a `judge` outside the lineage; §8.7 item 3 sorts it by its `seq`,
item 13 carries the `entry` of a discarded record, the `UNAVAILABLE`
clause names carried bytes as bytes in hand; §9.4 admits class items
`{codeHash}` among `registries`, hex20 elements first and class items
after them, each part ascending and without repeats, and its completeness
rule admits an emitter by the code hash of its account at the log's
block; §9.6 follows for the kit; §7.4's lineage names the joined pile.
`HARNESS.md` follows in the input's `entry` spelling, the `registries`
element forms, the three new no-label conditions, the sixth finding name,
and the `discarded` row.

**The review seat.** One reader took the diff hunk by hunk against the
whole sections and found four blockers and six majors, all wording that
still assumed the old rule: §7.4 read the lineage over the supplied pile
while §8.1 redefined the pile a section later; §9.6 forbade an account
proof of the emitter that its own new sentence required; §9.1 was titled
for two forms and its four blanket exclusions said "in either form", so
the carried form inherited none of them; the comparison of `entry` was
split between a transport spelling and bytes; the preamble, §6.3, §9.1's
"never the contract", §9.6's "for both forms" and "where the kit claims
the bytes", and §12.3 still counted two forms. Every one is folded, and
the reader confirmed that the new sentences' section references point
where they claim, that `FOREIGN` collides with no §10 token, that the
finding's `position`, arguments, `hard` flag and once-per-byte-string
rule agree across §8.2, §8.4, §8.7 and the harness, and that no em dash
and no "not X but Y" entered with the amendment.

**The corpus.** The generator's predictor follows the law in the record's
eighth member and its form test, the dedup over eight members, the pile
join, the finding, and the class items' form and order; thirty-one hand
cases witness the carried form (a carried ledger entry, carried bytes
also supplied, junk, empty bytes, a stranger's entry, two records
carrying one byte string, a discarded record's bytes, `UNPROVEN` and
`VOID` records' bytes, the hash mismatch, the odd spellings, the dedup
with and without `entry`, a carried branch that opens a gap, a carried
twin, a carried prev mismatch, the finding's sort at position 0 and at
the entry's `seq`, the `DISCARDED` row with its `entry`) and fourteen the
class items (each form and order refusal, two windows differing in a
class item alone); the randomized ledgers gained five carried faults.
Seed 1 stands at 3616 canon cases, 29 signing cases, and 602 audit
inputs; the criterion against the predictions under seeds 1 to 4: zero
divergences, zero prediction disagreements; against the earlier core on
the earlier corpus: zero divergences, so no answer of the earlier text
moved. Branch arms: 637, of which 35 unwitnessed, arm for arm the ones
the earlier core leaves under the same tracer, every one of the fourteen
new arms witnessed on both sides under every seed (`BOUNDARY-AUDIT.md`).

**Implementations.** Three implementations written from the amended text and the harness alone, each by a seat that never read the criterion or another seat: Rust (2,250 lines, k256 for the curve arithmetic and nothing else of the grammar), Python (1,563 lines, the standard library), and Ruby (the standard library, keccak and secp256k1 hand-written). Each agrees with the criterion on every input of the corpus (3616 canon cases, 29 signing cases, 602 audit inputs, every compared member of every command's output, 7,863 comparisons) and under seeds 2, 3 and 4 alike, and across fuzz campaigns of 112,211 (Rust: 109,990 random plus 2,218 in six targeted batteries), 220,021 (Python, two runs) and 100,000 (Ruby) comparisons on stdout and exit code together, with zero divergences, zero panics, zero hangs, and every exit code 0 or 2. Two seats met one divergence class each on their first corpus run, each the seat's own bug (a repeated member name unrefused in the audit reader; a language error in an ordering test) and neither a reading of the text; the Python seat met none. The readings the seats chose and confirmed against the criterion are the text's: the lineage of §7.4 over the joined pile, the carried bytes of a discarded or uncounted record entering the pile and grounding no finding, `entry` compared on its bytes, class items after addresses and each part strictly ascending, a record refused unless one window holds its block and its sender together. No seat found a contradiction between the text and the harness; the one friction named was a language trap (a runtime that panics on a non-UTF-8 argument) and not a gap.

**The chain-facing side.** The reference scanner reads the carried form
(the data decoded as one `bytes` value whose `sha256` is topic 2 gives
the record its `entry`; anything else carries nothing) and the class
items (both forms' topic 0 queried by the lineage keys' sender topic
without an address filter, the emitter's code read at the log's block);
the fifty-six recordings replay with their query member rewritten to the
two-word topic filter, results and fragments unchanged, and ten
hand-written recordings (57 to 66) witness the carried form's five data
refusals and its acceptance, the class item's admission, refusal and
mixture with an address, and one transaction emitting both forms for one
hash.

**Naming.** The criterion `impl-py/` now differs from the core named on
2026-09-06 in `glaudit.py` alone; its release digest is

    0x75dbdb2c4edf47b82ed4e7da442e04bfc30584716332f41c3cda6d12475d8a51

computed by `galeed-conformance/criterion-digest.sh` over the five files
of `impl-py/`, and §12.5 names it on 2026-09-16; the digest named on
2026-09-06 (`0xa611535d05739deb80739f23064ba372ac2dc1f5483f7a86e2296590aea505f7`)
is superseded and stands here. `galeed.papers/1` §13.4, `galeed.roster/1`
§10.4 and `courtevidence/1` §8.4 name the new core, their own cores
unchanged, and §13.5, §10.5 and §8.5 name the digests their scripts
compute over that line: `0x1bbbc141ffd2ced1d9a51d0d52dd2258519268375f7452167f7d93543b41f723`, `0x8cd984a17c7bbf211edb0417dcdac674bd07f5745daef1cd60691e52d30ed275`, `0x69ad124501f7d1a0e6a64f2268b21547aad2c206cb9137769892944864155d3b`.

## Round 13: textbook revisions after the ERAVON cross-check

Four passages of prose written before Round 12 still described the basis
as naming addresses only and the anchor as the registry form only. Each
states no predicate; each is now brought to the text the predicates have
read since 2026-09-16.

- §6.2: the venue "emits the registry form or the carried registry form",
  the reader lists declared venues "by address or by the class item whose
  `codeHash` the seat claims (§9.4)", and the clause "since a basis names
  addresses and never code" is gone.
- §6.3: the same two changes in the sentence that states when a ruling's
  call is its own anchor ("a reader's basis admits the venue, by address or
  by class").
- §9.1, the creation-transaction sentence: "the containment test the
  registry form and the carried registry form share".
- §9.1, the exposure paragraph: the carried registry form shares the
  registry form's exposure, and a reader who names a class item charges
  the seat with every word any contract of that code echoed.

Nothing else moved. The core is the one §12.5 names: `criterion-digest.sh`
recomputes `0x75dbdb2c4edf47b82ed4e7da442e04bfc30584716332f41c3cda6d12475d8a51`
over `impl-py/` unchanged; `corpus/gen.py --seed 1` rebuilds the committed
corpus byte for byte; `compare.py` over it reports 3616 canon, 3616 check,
29 sign and 602 audit inputs with zero divergences and zero disagreements
with the generator's predictions; the scanner replays all 66 recordings in
`galeed-core/fixtures/` with output equal to each recording's `expected`.
The text's own sha256 after this round is `0c893e8d8d2ab4a403b70c2e1d499f341295f72e5b39921038590217b4a81a03`
(2026-09-17).

## Textbook revision of 2026-09-24: the two ledger laws described independently

The judge ruled on 2026-09-24 that `galeed/1` and `zikaron/1` describe
themselves independently, neither naming the other, and that the ZIKARON
law describes itself as a general evidence ledger. Five passages of this
text moved, none stating a predicate: the preamble (one standalone
sentence), §5.6's requirement on future domain literals (distinct from
every literal of any other law whose messages share this shape), §5.7's
list of what a judge's key signs (no domain of this law), §7.5's
parenthetical (any other ledger law; a genesis under any other law fails
§4.3 the same way), and §12.4, retitled "Other ledgers on one key" and
reduced to the rule it carries (anchors carry no spec namespace; a hash
anchored under any other law by a key of this lineage stands in `MISSING`
for good; one key, one ledger law). Every [E], [C] and [X] predicate is as
it was. The core is the one §12.5 names: `criterion-digest.sh` recomputes
`0x75dbdb2c4edf47b82ed4e7da442e04bfc30584716332f41c3cda6d12475d8a51` over
`impl-py/` unchanged; `compare.py` over the committed corpus at seed 1, the
criterion standing as its own candidate, reports 3616 check and 29 sign
inputs with zero divergences and zero disagreements with the generator's
predictions. The text's own sha256 after this revision is
`b70c3d317c61e234c9b6cdcdcd32c0c749793401a77375dea51acd11a6690ae3`.

## Textbook revision of 2026-10-14: the covenant

The English name of the `amanah` on the face of the text is **covenant**
(Covenant at the head of a sentence), where it was standing orders; the
spec token `amanah` and every member name are as they were, and the
Chinese 判法 is untouched. In `galeed/1` fifteen passages (the opening sentence, one in §5.6, five in §6.2, §6.4's `clause` row, one in §6.9 and six in §11) changed, every one a
noun phrase and none a predicate; the article and the verb follow the
singular ("the covenant names a bench", "the covenant's and the forum's").
The core §12.5 names is unchanged: `criterion-digest.sh` recomputes
`0x75dbdb2c4edf47b82ed4e7da442e04bfc30584716332f41c3cda6d12475d8a51` over
`impl-py/` unchanged in every byte; no corpus input,
prediction or answer moved, the corpus vectors that carry the words
"standing orders" inside an entry body being sample bytes the law does
not read. The text's own sha256 after this revision is
`3c616ccadaed2b2980833c128ca2f99e4d24e0eddb0b94c171f4b0396c6ec979`.

## Revision of 2026-10-16: the chain as the ledger

**Why the text moved after its naming.** Under the text named on
2026-09-16 a ledger was a pile of byte strings a reader held beside the
chain, the chain carried at most a hash of each entry, and the one place
the bytes were on the chain by law was a venue's ruling transaction. A
judge who anchored a hash and kept the bytes left the covenant, the
corrections, the successions and the recipient keys where only the judge's
own copy could serve them, and a client that wanted to read a judge's
rulebook before signing read a copy or nothing. The judge ruled on
2026-10-16 that the chain be the ledger: every entry travels as the bytes an
anchor record carries, the audit takes two inputs, and the law is amended
in place during the development period and the core re-named by the same
act of §12.5, the superseded digest standing here. What changed: §8 takes
the root and the anchor set with its basis, and nothing else; §8.1 defines
the carried byte strings (the `entry` of every record, whatever its
`sender` and `verdict`), the lineage over them, the trim, and the ledger as
the carried entries whose `judge` is in the lineage and which at least one
counted undiscarded record carries, with no pile, no retrieval set, and no
unavailable list; §8.5 reconciles forward alone (`MISSING`) and §8.7's
`ANCHORED` names, for every ledger entry, the counted undiscarded records
whose `hash` is its `entry_id`; §8.6 says what records that do not count
make of their bytes; §8.7 carries twelve items and thirteen members, the
label order `BROKEN_CHAIN`, `UNPROVEN` (a record the chain did not prove
whose hash no undiscarded counted record has), `GAPS`, `COMPLETE`, and the
`UNPROVEN`, `VOID` and `DISCARDED` rows with the `entry` their record
carried; §9.1 reads one form, `Anchored(address indexed sender, bytes32
indexed hash, bytes entry)`, whose data decodes to one `bytes` value whose
`sha256` is topic 2 or carries nothing, the two earlier forms gone; §9.4's
basis has one member, `chains`; §9.6's kit carries the bytes; §5.7
publishes every entry by such an anchor and hands a seat only to a key that
never served; §6.2's `amanah` carries an optional `quotes` object; §10
names six finding names; §11 and §12.3 and §12.4 follow. `HARNESS.md`
follows: the audit input of three members, the `entry` in the transport hex
spelling, the thirteen-member report, the label set.

**The review.** Three readers (the law texts; the corpora and harness
contracts against the laws; the ecosystem: the registry and its suite, the
seventy-five recordings, the scanner, the venue law, the cross-reference
table, the forbidden-word grep, the three questions) and ten implementers
(gl1 in Rust, Node.js and Python; the registry law in Rust, Node.js and
Python; the papers law in Rust and Node.js; the evidence law in Node.js and
Python), each implementer writing its program from the texts and the
harness contract alone, never reading a criterion or a generator, and
comparing it to the criterion run as a black box.

**Round 1.** Every implementation measured zero divergences on every seed
of its corpus on its first run, and zero disagreements with the criterion
beyond the corpus (gl1: Rust 118,068 inputs, Node.js about 42,000 distinct
inputs in 70,579 invocations, Python 21,475 inputs and 116 one-line mutants
of its own implementation, of which fourteen survived every seed and each
was then given a witness on which the criterion agreed). The corpus reader
recomputed 191 predictions by hand and ran its own readings of the four
laws over seeds 1 to 6 with zero disagreement, and named twelve boundaries
the corpora witnessed on one side. The law reader found twenty-four
defects and twenty-eight doubts, every one wording and none a divergence of
a measured answer: §6's preamble counted seven members of the anchor record
where §9.4 reads eight; §9.1 and §9.6 said a log carrying nothing stands in
`MISSING` where §8.5 and item 5 decide the row; §8.5's gloss named one of
four ways a hash is `MISSING`; §10 said a rejection token reaches no finding
while `CARRIED_MALFORMED` carries one; §8.7 item 8 spoke of bytes "under
another word"; `FOREIGN` named a finding's `token` and a reading verdict;
§7.3's walk sentence was affirmative where §6.6 forbids; §12.4 read as
alternatives where §8.4 gives both. The ecosystem reader found the scanner
diverging from §9 in four places (a receipt without a status field exited
2 where the text says "not an anchor"; a null `eth_getLogs` became an empty
set; the chain's head was never read; the class emitter's code was read
before the cheaper tests), a recording whose expectation the text did not
make (an undecodable signed envelope read as "no sender"), and the
fixtures' independence claim circular. Folded, all of it: the wording
above; §8.1 now says a succession carried only by records that do not
count extends the lineage and is no ledger entry, so authority never moves
to its `to`; §8.4's finding reads "a record that has verdict counted and
that the trim did not discard"; §9.1 says a transaction has a sender
exactly where the chain validates it by secp256k1 recovery, that a verifier
that cannot tell has not scanned the basis, and that an envelope naming
another chain is not an anchor; §3.5 gained the examples `0-`, `1-2`,
`[1 -2]` and `[1,-2]`; §12.1 compares inputs that pass §3.5 tests 1 through
5. The corpus grew from 4105 cases to 4178 (3637 canon, 51 sign, 490 audit,
12 misuse argument vectors): the hash-only counted record beside an
`UNPROVEN`, a `VOID` and a discarded carrier of the same bytes; the
`UNPROVEN` label shadowed by no discarded counted record; the `DISCARDED`
rows' order; a stranger-signed and a body-faulty succession carried by the
root and by the stranger; the case variants of a type and a kind; the
numeric runs and the whitespace variants; the recovery that never forms
`r + n`; the `sign` surface at the domain's and the key's edges with its
misuse exits; the misuse argument vectors of every command. `compare.py`
runs with the corpus directory as working directory, runs the argument
vectors and the exit-2 sign cases, checks the predicted counts, and writes
its record where the caller says. Branch arms: 637, of which 27
unwitnessed, the harness-misuse arms the corpus now reaches through
`compare.py` outside the tracer's measure and the unreachable class
(`BOUNDARY-AUDIT.md`). The scanner follows §9 in the four places, reads
`eth_blockNumber` on every chain, fails on an envelope it cannot decode,
and refuses an envelope naming another chain; the recordings were re-made
against the reference registry and grew from fifty-seven to seventy-five,
four of them (25, 68, 69, 70) recording a scan that fails with `expected`
null; the registry's suite grew from thirteen to seventeen tests with the
code and its codeHash `0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443`
unchanged. Court f3d8c631.

**Round 2.** The thirteen seats re-measured on f3d8c631. The three `gl1`
implementations ran their round-1 builds unchanged over the regenerated
seed 1 and seeds 2 to 6 with zero divergences and zero differences from the
predictions (46,957 comparisons each), and zero disagreements beyond the
corpus (Rust 36,580 inputs; Node.js 53,042 invocations, the Node seat
finding and fixing one bug of its own, a command lookup that inherited the
runtime's prototype names; Python 33,657 invocations and 117 mutants, of
which seed 1 killed 113, the survivors being two equivalent mutants and the
two lenient readings of an odd digit count, each then given a witness). The
readers' findings were wording and witnesses. The round-1 sentence of §8.1
claimed more than the walk does: a `VOID`-only succession beside a counted
twin to the same key moves the seat through the twin, and a counted
succession the retired key signed moves nothing; §8.1 now says that the walk
moves no authority by a succession no counted undiscarded record carries,
and that the entries its `to` signs at positions 1 and above grade
`AUTHORITY_MISMATCH` wherever no ledger succession signed by the key in
office has moved the seat to that key. §8.5 and §8.6 state the ledger-entry
condition in full (bytes that pass §4.3 with a `judge` in the lineage); §8.3
names a record where it named a transaction; §9.3 reads the designator at
the end of its block; §9.4's failure list names the undecodable signed
envelope and reads the chain's head whatever a range's registries; §12.3
names `MALFORMED`; the intro's attribution and the indentation of §1, §3.5
and §9.1 were set. The corpus grew to 4204 (3637 canon, 52 sign, 500 audit,
15 misuse): a root-signed succession whose signature fails §4.3, carried by
the root and by a stranger; the `VOID`-only succession beside its counted
twin; the retired key's counted succession; two odd-digit `entry` spellings
whose padded or truncated reading would hash to the record's `hash`;
`len(M)` at 999; command names that are inherited property names of a
common runtime. Branch arms 637, 27 unwitnessed, the same arms. The scanner
tests the envelope's hash before any field of it (fixture 76, a node answer
whose envelope fields were altered, a failing scan); the venue replay gained
a drawing reference venue; the replay's build products left git. Court
fbf1cd5f.

**Round 3.** The confirmation round re-measured the folded text: the three
`gl1` implementations ran their round-2 builds unchanged with zero
divergences on seeds 1 to 6 (47,041 comparisons each) and zero
disagreements beyond the corpus (Rust 16,687; Node.js 11,937; Python 9,159
invocations, the Python seat's 117 mutants now all killed by seed 1 but the
two equivalent ones). Every reader and every `gl1` seat read the round-2
sentence of §8.1 once more and found it still too wide where the uncounted
succession's `to` is the root or the key already in office (a succession to
the key in office is lawful under §7.3, and the root holds the seat from
position 0 without any succession moving it there), and too wide where
§7.4 does not admit the succession; §8.1 now says that such a succession
extends the lineage where §7.4 admits it, that the walk moves no authority
by it, and that the entries its `to` signs are graded by §8.2 against the
authority the ledger's own successions set, `AUTHORITY_MISMATCH` at every
position 1 and above where that authority is another key. §9.3's two
sentences on the designator name both boundaries (every block at whose end
it stands and the block after each such block; until the block after the
one in which it is gone); §9.4 says that a measuring contract that cannot
read a file as an audit input answers with the `NO_LABEL` object (§12.1).
The corpus grew to 4210 (506 audit): an uncounted succession to the root
itself, the same beside a counted twin, and a `VOID`-only self-succession
beside the root's own entries. Branch arms 637, 27 unwitnessed, the same
arms. Court f9fbca9b.

**Round 4.** The confirmation of the round-3 fold: the three `gl1`
implementations ran their builds unchanged with zero divergences on seeds 1
to 6 (47,077 comparisons each) and zero disagreements beyond the corpus
(Rust 5,442; Node.js 1,746; Python 3,259 invocations); every reader found
§8.1 and §9.3 reading one way. The one sentence left was §9.4's new
parenthetical, which cited §12.1 for a rule the measuring contract states
and used "read" where the contract uses it for the opposite outcome; it now
says that the `NO_LABEL` object is the output of the well-formedness test
and of nothing else in this law, that a program under a measuring contract
whose reader refuses a file's bytes as an audit input answers with the same
object (§11), which stands on §12.1's compared surface, and that a path it
cannot open is that contract's misuse and no output of this law. Court
0efa3d8b. The law reader then read the folded sentence in its section once
more and found it one way; the texts were named.

**Naming.** The criterion `impl-py/` differs from the core named on
2026-09-16 in `glentry.py` (the `quotes` row) and `glaudit.py` (the two
inputs, the carried ledger, the forward reconciliation, the thirteen
members); its release digest is

    0x58b621c37880c60ff88380c6a90c16f6eeb18a24fc31949bd31796ee770e4a0d

computed by `galeed-conformance/criterion-digest.sh` over the five files of
`impl-py/`, and §12.5 names it on 2026-10-16; the digest named on 2026-09-16
(`0x75dbdb2c4edf47b82ed4e7da442e04bfc30584716332f41c3cda6d12475d8a51`)
is superseded and stands here. `galeed.roster/1` §10.4, `galeed.papers/1`
§13.4 and `courtevidence/1` §8.4 name the new core, and §10.5, §13.5 and
§8.5 name the digests their scripts compute over that line: `0xd668449c05a55b5900ab8dc96b1b9e5d0b52a9970ce0e50aabb54ccbb08aa3cd`,
`0xbb609940c971aebc55ece09242ee6e73904fcb0c0e31b426a2f817acc61b33d9`, `0xab6adc2620d5ee25c1899cb447dbf6dff1111a1826b4cf3164b016ecd4ab3d4f`. The text's own sha256 at the naming is
`c7fe108d5721cd4ebcab9954e0952fbce365f01dd2d741f4a19a880ccb4ba97d`.


## Revision of 2026-10-23: retirement, migration, and continuation

**Why the text moved after its naming.** The judge ruled on 2026-10-22 and 2026-10-23 that moving a key and moving to
a later ledger law are routine acts the desk completes in one step, that a
key stolen after it was moved can do no harm anywhere, and that the laws
guard against outside attackers and set no mechanism against an operator's
own mistakes or a guild's internal affairs. The five laws were amended in
place during the development period by the judge's itemised draft of 194
changes (2026-10-23), each existing passage drawn from the base by script
and occurring once in it; the cores move with them and are named again by
the same acts, the superseded digests standing here.

**What changed.** §7.4 defines a key's retirement: the smallest
`blockTimestamp` of the records of the anchor set, on any chain and
whatever their `sender` and `verdict`, that carry a byte string passing
§4.3 that is a `succession` or a `migration` the key signed; a key has
retired at a record whose `blockTimestamp` is later than that, and the
lineage is extended only by a succession some record carries at which its
signer has not retired. §8.1's trim discards, beside every record whose
sender is outside the lineage, every record at which its sender has
retired, into `DISCARDED`. §6.6a adds the eighth entry type, `migration`
(`spec`, a token, and `statement_md`), and §7.3 and §8.2 close the ledger
at a migration the key in office signs, whatever successions share its
position. §5.7 has a seat carry every succession and migration on every
chain of its basis, carry them on a chain it adds before anchoring there,
and anchor nothing under a new law on a chain before it carried the
migration there. §12.3 states the continuation: a successor law's genesis
signed by the same key that names this ledger's root and the migration's
`entry_id` continues this ledger, which is then its history; a law that
succeeds this one states the paragraph in its own text. §1, §7.6, and §9.2
name the one comparison of two records' times; the passages that read "a
lineage key" read "a lineage key that has not retired" wherever an anchor
is counted; and the draft's standing corrections of the base (§8, §9,
§9.1, §9.2, §9.3, §9.4) are folded. `HARNESS.md` is unchanged but for one
word (the trim's `DISCARDED` rows).

### Round 0: the checkpoint

The judge's revised text was taken whole and rewrapped at the house width;
§12.5 returned to its unnamed form. The core moved in two files:
`glentry.py` knows `migration` and its table, and `glaudit.py` computes the
retirements before the lineage (`_lineage(root, entries, records)`), trims
by both grounds, and closes the walk at a migration. Against the core named
on 2026-10-16 over that day's corpus the revised core differs on no case:
every record of that corpus shares one `blockTimestamp`, so no key retires
at any record. The corpus gains the `migration` body table (fifteen cases
and its row in the round-11 table) and twenty-nine audit scenarios at
distinct block times, each with its reversed twin where the arrays reverse
(`retire_*`, `retired_*`, `migration_*`: the retirement's own second and
one second after it; a stray anchor, a fork, a late succession, and new-law
bytes from the retired key, carried by the key itself, by the successor,
and by a stranger; one chain and two, the smallest time across chains; a
record of any verdict; a second succession at a held position; a migration
that closes, one beside a succession, one out of office): 3656 canon, 52
sign, 564 audit, and 15 misuse cases, the criterion agreeing with every
prediction of seed 1; one hand label the generator's own predictor
corrected before the corpus was written (a stranger carrying the published
succession earlier than the seat's own record discards that record, under
a basis that scans the stranger). `bcov.py core`: 7928 cases, 654 arms, the
same 27 not both-sided as before. Court 9bbafa62 was the base.

### Round 1: twenty seats, then the fold

Four readers (A the five laws whole, B the venue law and the contracts, D
the corpora's witnesses, E the tooling), twelve implementers (Rust, Node and
Python for each of `gl1`, `gro`, `gpp`, `gev`, the Python `gpp` new), and
four audit seats (SEC, VULN, ADV, FUZZ) ran on Court e4b0cb40. The three
`gl1` implementations, each its earlier build brought up to the revised
text from the law and `HARNESS.md` alone, agreed with the criterion and
with every prediction on all six seeds (7,943 comparisons at seed 1 and
7,941 to 7,943 at each of seeds 2 to 6), and with the criterion run as a
black box over 35,333, 33,877 and 32,726 probe inputs of their own,
weighted to the revision (retirements at their own second and the next,
across chains, by any sender and verdict; migrations closing, beside
successions, after gaps; skewed clocks; corpus mutants). No divergence and
no disagreement anywhere; the readers found the core ready and the prose
behind it in a few places.

The fold changed prose alone; the core is unchanged. The trim of §8.1 is
named so wherever the text said "the lineage trim", and §8.4's discarded
record is "an act of a key outside the lineage or of a key after its
retirement". The retirement is stated as §7.4 decides it wherever the text
said "the block time of the first record that carries it" (§5.7, §6.6a,
§9.3, §12.3): the earliest block time of a record carrying any succession
or migration the key signed. §5.7 states the seat's ordering in block time
across chains: every entry the ceding key signed is anchored at block times
earlier than every record carrying the succession or the migration on any
chain of the basis, the successor re-anchors what a chain's clock places
after the retirement, and under a new law a seat anchors on each chain only
after, and at a block time later than, its own record carrying the
`migration` there, which is what makes §12.3's claim hold under every cut
of the basis (reader A's P7, the Node seat's D5). §6.6a's closing names the
migration the ledger holds; §7.4 orders two records by time, admits no
succession first carried after its signer's retirement, and says that a
ledger succession it does not admit still moves the walk, so the walked
authority can be a key outside the lineage (the Node seat's D1); §7.5,
§7.6, §8.1 to §8.7 read "undiscarded" or "a key that had not retired at it"
where they count a lineage key's record. §11 gains the chains' clocks: a
retirement across chains is as good as the clocks of the chains a basis
admits. §12.3 carries the judge's continuation clause (the supplementary
draft of 2026-10-23): a law that succeeds this one keeps the `entry_id` of
§2.1 and counts the anchor form of §9.1, so that a venue that cannot change
takes and anchors the rulings of a seat that moved to it.

The corpus gains thirty hand-built scenarios with their twins at the
boundaries the readers found unwitnessed or one-sided (624 audit cases): a
retirement by an `UNPROVEN` record, the trim of a retired key's `UNPROVEN`
and `VOID` records, a hash-only record and malformed bytes that retire
nobody, a resignation and a keybinding that retire nobody, a succession to
the key itself, the smallest time over a succession and a migration, the
retirement at second 0 and at 2^53 − 1, two migrations at one position, the
closure across a gap before and after it, a migration carried `UNPROVEN` or
`VOID`, a type spelled like `migration`, the new law on two chains read
whole and cut, a lagging chain and an early clock, a stray succession at a
position never held, junk at and after the retirement second, and the walk
naming a key outside the lineage; the notes of earlier cases whose records
all sit at one second no longer call their key "retired". Every hand label
agrees with the generator's predictor, and the criterion agrees with every
prediction of seed 1 and of seeds 2 to 6. `compare.py` now counts a case
both sides fail to answer, compares the predicted `entry_id` and canonical
digest, checks the criterion against the predictions alone where no
candidate is named, and exits 1 on any divergence or disagreement (reader
E's F1). `bcov.py core`: 7988 cases, 654 arms, the same 27 not both-sided as before.

### Round 2: twenty seats on the folded text, then the fold

The same twenty seats ran on Court d26257e4, which holds round 1's fold and
the judge's two drafts. The three `gl1` implementations, run unchanged from
round 1, agreed with the criterion and with every prediction on all six
seeds (48,013 comparisons for each program, the predicted entry ids and
canonical digests included) and with the criterion run as a black box over
43,542, 45,960 and 40,188 probe inputs of their own; none of them changed
a byte. Round 2 is therefore this law's closing round. Reader D's mutants
of the criterion found one boundary witnessed in one order only (a
migration carried before a succession by the same key); the implementers
found prose that said less than the predicates.

The fold changed prose alone. §1 says that the retirement decides which
records count and which successions extend the lineage. §5.7 bounds an
entry by the earliest counted, undiscarded anchor and has the seat anchor
the new law on a chain only after the earliest record there that carries
the `migration`. §6.6a states the retirement of a migration's signer
without the condition of the ledger holding it, and says that nothing it
anchors under the new law at a later block time enters the reconciliation,
the findings, or the `MISSING` list, those records standing in `DISCARDED`.
§7.4 is the one place a predicate of the grammar orders two records by
time. §8.1's carried entry outside the lineage is no act of the ledger's
lineage, the key a ledger succession put in office outside it included, and
a reader who meets an excluded address a ledger succession names asks for a
record carrying that succession at which its signer had not retired; §8.7's
`EXCLUDED` paragraph says the same. §8.4 and §8.5 say "at a record at which
it has not retired" where they said "before its retirement", and §8.4 reads
a record carrying any succession or migration the key signed. §11 says
that a retired key's own records count for nothing in an audit holding any
such record, and §12.3 that a reader auditing a migrated ledger under any
cut reads no new-law anchor into it and gets the label its own records earn
under that reading.

The corpus gains twenty hand-built scenarios with their twins (664 audit
cases at seed 1, 662 to 664 at seeds 2 to 6): the migration carried before
the later succession, with a stray after and at its second; a key that
retires before it is named, and the successor carrying the succession that
admitted it; a stray migration at a position never held, before and at the
succession's second; a seq-0 succession, a seq-0 migration and a
succession under another spec, each retiring nobody; one retirement second
on two chains with a stray on a third, at it and a second later; a
retirement at 2^53 − 1 with a stray at that second; a migration out of
office; a retired key's migration re-carried by the successor; the new law
between the two chains' carriers, read whole and with one chain cut; a seat
that kept §5.7 read whole and with a chain cut below the migration; and the
walked outsider admitted later by a lineage key's `VOID` succession, beside
the same succession after its signer retired. The sign corpus gains a
duplicate key and a value outside the charset (54 cases). `compare.py`
passes a case only where its comparison ran to the end and found every
member equal: an unparsable answer, a predicted count the report lacks, a
case with no prediction and an empty corpus are disagreements, and the sign
prediction is compared member by member. Seed 1 measures 8,030
comparisons, 654 arms, the same 27 not both-sided.

### Round 3: the confirmation and the comparator

This law closed in round 2 and was not under review in round 3. Its three
`gl1` implementations, run unchanged since round 1, agreed with the
criterion and with every prediction on all six seeds of the round-2 fold's
corpus, and agreed again after the round-3 fold through the comparator
described below (three programs by six seeds, each run exiting 0 with no
divergence and no disagreement). The corpus is unchanged: 664 audit cases
and 54 sign cases at seed 1.

`compare.py` takes the manifest as the corpus (reader D of round 3). Every
entry is a case and the files it names must exist; a file of the corpus no
entry names stays a disagreement. Each category's prediction keys are
required, an argument-vector case passes only with a null prediction, exit 2
and no output, and the audit answer's shape is read from the prediction: a
`NO_LABEL` answer is exactly `{"ok":false,"reason":"NO_LABEL"}`, any other
carries `label` and every member a predicted count names. An unreadable
manifest is a disagreement rather than a traceback. Measured on a copy: each
of these shapes, a manifest whose files are deleted, a deleted file, a
dropped prediction key, an argument-vector case with a prediction, an empty
sign prediction, an empty manifest, a file no entry names, an answer without
`label`, a `NO_LABEL` answer with a member more, and an answer lacking
`discarded`, exits 1; the committed corpus exits 0. The four generators and
the three family comparators write no bytecode into the criteria's trees.

### The naming

§12.5 names the release digest of the `galeed/1` core,
`0xbff37a5daa94411829ccb8849f2f9db4b66815a9c4d7dce7710998038b4322d9`, named
on 2026-10-24 on the text as it now reads, which has sha256
`0x77c47d078544ee9eb5308c41da4c6f78fa3c7b6f49e30e619e7313474c922879`. The
three `gl1` implementations agreed with it, run unchanged, in rounds 2 and 3
and through the manifest-driven comparator after the round-3 fold. The
digest named on 2026-10-16
(`0x58b621c37880c60ff88380c6a90c16f6eeb18a24fc31949bd31796ee770e4a0d`) is
superseded and stands here.

§12.1's fuzz campaign ran on the named core: 116,212 fuzz samples over
`check`, `canon`, `sign`, `audit` and the harness's misuse, drawn by the
three `gl1` seats' own round-1 and round-2 generators with fresh seeds,
about 29,000 of them mutations of corpus inputs, each run on the core and on
all three implementations unchanged (Rust, Node, Python). Every
implementation returned the core's exit code and output byte for byte on
every sample, with no panic, hang, nondeterministic answer or wrong accept,
one sample in eight run twice on every side; the samples reached every §10
token, every §3.5 token of tests 1 to 5, all four labels and the `NO_LABEL`
object, all six findings and all eight lists. Each implementation is past
the hundred thousand samples §12.1 asks of one.

## Revision of 2026-10-30: the second of the handing off

**Why the text moved after its naming.** A key hands the seat on: its
succession sits at `seq` k, the record carrying it has `blockTimestamp` t,
and the key retires at t (§7.4). In that same second the key's tooling sends
one more record, carrying an entry the key signed at a position after k (a
double click, a tool's resend, another machine). Under the text named on
2026-10-24 the key had retired only at records later than t, so that record
stood, its entry was a ledger entry, §7.3 read a key signing after it handed
off, and the whole ledger read `BROKEN_CHAIN`; the same record one second
later fell into `DISCARDED` and the ledger read whole. The judge ruled on
2026-10-30, on the GALEED seat's proposal of its eighteenth round, that only
the ceding key's own entries fall (a law guards against outside attackers
and sets no mechanism against an operator's own mistakes; here the mechanism
closes a class, the ceding key's signatures at positions after its handing
off in the second of that handing off, on every chain and whatever tool sent
them, and the victim it protects is the judge or member whose ledger a
resend broke for good and every reader who failed them on it). The law was
amended in place during the development period by the judge's itemised draft
of eight changes, each existing passage drawn from the base by script and
occurring once in it; the core moves with it and is named again by the same
act, the superseded digest standing here, and the three laws that embed this
core are pinned again.

**What changed.** §7.4 defines a key's **retiring seq**, the smallest `seq`
among the successions and migrations it signed that a record whose
`blockTimestamp` equals its retirement carries, and adds a second record at
which a key has retired: one whose `blockTimestamp` equals its retirement
and that carries a byte string passing §4.3, signed by the key, at a `seq`
greater than its retiring seq; in the second of its handing off what the key
signed at a position after it counts for nothing, and what it signed before
it, and what other keys signed, count as at any earlier record. The one
comparison of two records by time now also reads, at a record of that
second, the carried entry's `seq` against the retiring seq (§7.4, §7.6).
§7.4's admission reads "a succession carried by no record at which its
signer has not retired extends nothing"; §8.1, §8.4, §8.6 and §11 say "at a
record at which it has retired" where they said "after its retirement", and
§8.4 names the records of the handing off's own second among those by which
no fork can be manufactured. The three sub-laws' texts are unchanged but for
their embed sections.

### Round 0: the checkpoint

Court 51b125bc was the base, byte-equal in every GALEED file to the package
of 649120da the judge's draft was drawn from. The draft's seven passages
were applied by script (each occurring once) and rewrapped at the house
width; §12.5 returned to its unnamed form, as did §13.4 and §13.5 of
`galeed.papers/1`, §10.4 and §10.5 of `galeed.roster/1` and §8.4 and §8.5 of
`courtevidence/1`, since the digest each embeds moves. The core moved in
`glaudit.py` alone: `retirements` pairs each key's retirement with its
retiring seq, `retired_at` reads the carried bytes at a record of the
retirement's second, and its two callers (the lineage's admission and the
trim) pass the entries that passed §4.3; `_lineage(root, entries, records)`
keeps its signature, so `gppdoor.py` of the papers core calls it unchanged
and the three sub-law cores move by no byte of their own. The corpus
generator's predictor moved by the same rule; nineteen hand-built scenarios
(thirty-eight cases with their twins, built from eighteen entries of the
generator, two of which share one) had their notes rewritten to the revised
text, eleven of them with their hand label, and six scenarios with their
twins were added: the ceding key's resend at the position after its handing
off in that second and one second later, its entry at a position before the
handing off carried in that second, the resend on another chain at that
second, a stranger's entry and the successor's entry each carried by the
ceding key in that second. Seed 1 holds 3656 canon, 54 sign, 676 audit and
15 misuse cases, the criterion agreeing with every prediction; the papers
corpus (692 cases: six door expectations moved, the retired key's dispatches
of its own second now `DISCARDED` and the door's answers following) and the
evidence corpus (241 cases: three expectations moved, two bindings of the
ceding key's own second now `none`, one above a migration now the last
binding below it) were regenerated on the revised core and agree with it;
the registry corpus is unchanged and agrees. Seeds 2 to 6, regenerated in
scratch trees on the same generators, agree with the criterion on every case
of the four corpora (674 to 676 audit cases at each seed beside the 3656
canon, 54 sign and 15 misuse cases; 692 papers, 241 evidence and 660
registry cases at each seed). Run over the corpus of 2026-10-23, the revised
core differs from the named core on fifty-four of its 664 audit cases, the
twenty-seven pairs `succession_to_root`, `succession_to_prior_holder`,
`fork_by_retired_key`, `fork_retired_key_succession_ids_ascending` and
`_descending`, `succession_at_k_none_in_office` and `_successor_signs`,
`rand_ledger_01`, `_03`, `_10`, `_17`, `_18`, `_19`, `_20` and `_22`,
`succession_signed_by_retired_key_counted`,
`uncounted_self_succession_to_root`,
`void_only_self_succession_beside_counted_twin` and `_beside_root_entries`,
`retired_fork_same_second`, `retired_key_late_succession_same_second`,
`migration_then_entry_same_second`,
`migration_by_retired_key_out_of_office`, `closure_then_gap_same_second`,
`closure_after_gap`, `migration_carried_void_entry_same_second` and
`stray_migration_same_second_as_succession`, each with its twin, as the
judge's own delta listed them. Twenty-eight move in their label
(`fork_by_retired_key`, the two `fork_retired_key_succession_ids_*`,
`succession_at_k_none_in_office`,
`succession_signed_by_retired_key_counted`, `retired_fork_same_second`,
`retired_key_late_succession_same_second`,
`migration_then_entry_same_second`,
`migration_by_retired_key_out_of_office`, `closure_then_gap_same_second`,
`migration_carried_void_entry_same_second` and the random ledgers 01, 17 and
22, with their twins) and twenty-six in their lists and counts alone. In
fifty of them every difference is a newly discarded record of its sender's
retirement second carrying the sender's own entry above its retiring seq; in
the other four (`succession_signed_by_retired_key_counted` and
`retired_key_late_succession_same_second` with their twins) the lineage
refuses a succession carried only in such records, so that the key it named
and that key's own record leave the ledger. On every other case the two
cores agree. `bcov.py core`: 8042 comparisons, 660 arms (six new), the same
27 not both-sided as before; `papers`: 692, 509, 1. `BOUNDARY-AUDIT.md`
gains the section on this revision; `HARNESS.md` is unchanged.


### Round 1: six seats, then the fold

Three implementers (Rust, Node and Python, each seat's `gl1`, `gpp`, `gev`
and `gro` of the revision of 2026-10-23 brought up to the revised text from
the law and the harness contracts alone) and three readers (A the law, D the
corpora and the comparators, E the tooling and the digests) ran on Court
5e957f64. The first measurement, each seat's programs unchanged over the
round-0 corpora of seed 1: `gl1` diverged on 58 audit cases in every
language, the 27 pairs of the base corpus the revision moved and the two new
pairs the old rule reads otherwise, with the criterion's answer the law's on
each; `gpp` on 5 door cases (Rust, Node) or 1 (Python, whose door takes more
from the core's report); `gev` and `gro` on none, both reading the lineage
through the core's report. After one predicate change in `gl1` and the same
in `gpp`'s §9.0 view, all four programs of every seat agreed with the
criteria and with every prediction on all six seeds (8,057 comparisons at
seed 1 for `gl1`, 692, 241 and 660 for the others). The `gl1` fuzz campaigns
against the criterion run as a black box reached 110,000 (Rust), 121,567
(Node) and 105,254 (Python) samples over `check`, `canon`, `sign`, `audit`
and the harness's misuse, each past the hundred thousand §12.1 asks of one,
with zero disagreements, panics, hangs or nondeterministic answers (5,759,
4,277 and 5,211 samples run twice on both sides); the `gpp` probes (16,000,
12,688 and 6,000 door comparisons) and the `gev` probes (4,000, 7,560 and
10,951 picks) agreed everywhere. Reader A's 24 hand inputs, 7 alternative
readings run as mutants and 3,000 random scenarios, reader D's 49 mutants of
the criterion's retirement code over six seeds and 32 probes, and reader E's
conjunct-level counts over six seeds found no divergence; every reader found
the predicate single-valued and the core ready to name, and the prose behind
it in two places.

The fold changed prose and the corpora alone; the core is unchanged. §7.4's
gloss, which said that what the key signed at a position after its handing
off "counts for nothing" in that second, now states the predicate's two
uses: the records the key sends carrying such an entry count for nothing,
and a succession it signed there admits nobody whichever record carries it,
while what it signed at or before its retiring seq, what other keys signed,
bytes failing §4.3 and a record carrying no bytes count as at any earlier
record, and another key's record is read against that key's own retirement
(every seat: a program following the gloss would discard the successor's
record of that second carrying the ceding key's resend, where the core keeps
it and reads `BROKEN_CHAIN`, and no case of seeds 1 to 4 told the two
apart). The retiring seq names the byte strings of the retirement sentence,
those that pass §4.3 with the key as `judge`, over every record of the
anchor set whatever its chain, sender and verdict (A, D, Rust, Node, Python:
read loosely, succession-shaped bytes a stranger can make would lower it and
cut the successor out of the lineage). §7.6 names migrations beside
successions among the records whose times §7.4 compares; §8.4 reads "after
its retiring seq"; §5.7's re-anchoring sentence names the entries the ceding
key signed before its handing off. `galeed.papers/1` §10 check 4 reads
"carried only by records at which its signer had retired", and its §12
bullet names the records of the handing off's own second beside the later
ones and reads the ledger "as its keys anchored it at records at which they
had not retired"; `galeed.roster/1`'s two-rails paragraph counts none of the
ceding key's records at which it has retired, those later than its
retirement among them. Not folded: one phrase for the second throughout (A,
optional; the four phrases name one thing and the predicate fixes it); §11's
"at and after which" (exact as it stands); distinct block times for the
random ledgers (D: the hand-built cases witness the walk past a handing off
at every seed, and the random part keeps its role as mutation breadth);
renaming the cases whose slugs no longer describe their answer (the paths
would move; the notes are right).

The corpus gains sixteen scenarios with their twins at the boundaries the
seats found unwitnessed (708 audit cases at seed 1): the successor's record
of the handing off's second carrying the ceding key's resend or its late
succession (ledger entries, `BROKEN_CHAIN`), a stranger's record of that
second carrying the late succession (admits nobody), the ceding key's
hash-only record of its own resend beside the discarded byte-carrying twin
(`MISSING`, `GAPS`) and one second later, the handing off carried by the
successor alone, the resend carried one second before the handing off, a
body fault and a wrong signer in succession-shaped bytes a stranger carries
in that second (the retiring seq unmoved), the key's lower stray handing off
on a stranger's `VOID` record (the retiring seq moved down, the successor
outside the lineage; beside it the ceding key carrying the successor's
entry, `CARRIED_MALFORMED` at `FOREIGN`), a higher succession on another
chain, a migration and a succession of one second, the resend on an
`UNPROVEN` record, and two keys handing off in one second with the first
carrying the next key's entry. The notes of five cases whose records carry
no bytes no longer say as a rule that the key "has not retired" at its
retirement's second; two generator comments and the `_after` note follow.
The papers corpus rebuilds `disputed_beside_clean` with the ceding key's
disputed dispatch re-carried by the successor in the second of the handing
off, so that check 5's "some" has a witness again, and adds
`disputed_alone_successor_carrier` (693 cases); the evidence corpus adds
`root_binding_carried_by_successor_same_second`, rule 4's certain
`AUTHORITY_MISMATCH` witness restored (242 cases); the two hand-written
READMEs follow. `BOUNDARY-AUDIT.md` attributes the six new arms to the three
tests of `retired_at`, dates the one-arm sentence of 2026-10-23, and lists
the round-1 cases; `bcov.py core`: 8074 comparisons, 660 arms, the same 27
not both-sided; `papers`: 693, 509, 1. Seeds 2 to 6, regenerated on the
folded generators, agree with the criteria on every case of the four corpora
(706 to 708 audit cases at each seed beside the 3,656 canon, 54 signing and
15 misuse cases; 693 papers, 242 evidence and 660 registry cases at each
seed). The three seats' programs, run unchanged over the folded corpora,
agreed with the criteria and with every prediction on all four corpora of
seeds 1 to 6 (72 runs, zero divergences); the fold moved no answer of the
criterion, so round 1 is this law's closing round and the three sub-laws'
cores close with it.

Behaviour the seats recorded that the text decides and the fold leaves: a
key that signs two handing offs at different positions carried in one second
keeps the lower and the upper admits nobody, so a ledger that read `GAPS` or
`COMPLETE` under the text of 2026-10-24 can read `BROKEN_CHAIN` (the
successor's entry carried by the ceding key, `CARRIED_MALFORMED` at
`FOREIGN`) or `GAPS` (a `VOID`-carried lower migration); every such input
needs a second handing off the key itself signed, which §8.4's custody
covers and the judge's ruling places outside the law's mechanisms (Node,
Python).


### The naming

§12.5 names the release digest of the `galeed/1` core,
`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d`, named
on 2026-10-30 on the text as it now reads, which has sha256
`0x2a8f0b0d873f328c83ea8c61485108b39c9d1cf2fbb665c67fca22c8d5d5daed`. The
core is `impl-py/glaudit.py` as the judge's reference patch left it in round
0 (sha256
`0xa74becb1f1804214df9f2085d5ad73a7ba4d89304d838f9748a8ed88c991ff47`),
unchanged through round 1 and the fold. The three `gl1` implementations
agreed with it in round 1, after one predicate change each, on every case of
six seeds, and again run unchanged over the folded corpora. The digest named
on 2026-10-24
(`0xbff37a5daa94411829ccb8849f2f9db4b66815a9c4d7dce7710998038b4322d9`) is
superseded and stands here.

§12.1's fuzz campaign ran in round 1 on this core: 110,000 (Rust), 121,567
(Node) and 105,254 (Python) samples over `check`, `canon`, `sign`, `audit`
and the harness's misuse, drawn by each seat's own generators with fresh
seeds and built around the handing off's own second (the ceding key's
entries before, at and after its retiring seq, carried by the key, the
successor, other keys and strangers; one to three chains with clock offsets;
a succession and a migration twinned at one position; handing offs at
several positions and two keys handing off in one second; hash-only,
`UNPROVEN` and `VOID` carriers; junk, wrong-signer and `galeed/2` bytes),
each sample run on the core and on the seat's implementation, 5,759, 4,277
and 5,211 of them twice on both sides. Every implementation returned the
core's exit code and output byte for byte on every sample, with no panic,
hang, nondeterministic answer or wrong accept; the Node campaign's samples
reached all four labels and `NO_LABEL`, all six finding names
(`AUTHORITY_MISMATCH` hard and soft, `CARRIED_MALFORMED` at `FOREIGN` and
nineteen tokens), every list of §8.7, every `check` token and every `canon`
token; the Rust campaign counted 8,754 samples whose answer the revision
moved, the Node campaign 19,924. Each implementation is past the hundred
thousand samples §12.1 asks of one.
