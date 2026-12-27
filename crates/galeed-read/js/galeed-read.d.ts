export type Hex = string;
export type Uint = string;
export type Verdict = 'registered-as-declared' | 'pending' | 'broken' | 'not-as-declared' | 'undetermined' | 'out-of-scope';
export type Reason = 'PAYOUT_UNREAD' | 'SPLIT_UNREAD' | 'SPLIT_ABSENT' | 'NOT_ACCEPTED' | 'EARLIER_SEAT';
export type Role = 'judge' | 'guild';

export function load(wasm: BufferSource): Promise<Lib>;

export interface Lib {
  about(): { lib: string; law: 'galeed.payout/1'; splitStandard: Hex; splitCodeHash: Hex };
  open(q: Query): Session<Report>;
  precheck(q: PrecheckQuery): Session<PrecheckReport>;
  consent(q: ConsentQuery): Session<ConsentReport>;
  run(command: 'read-doc' | 'read-body' | 'verdict' | 'overall', file: Uint8Array | string): { exit: 0 | 2; stdout: Uint8Array };
}

export interface ChainTable {
  registry: Hex;
  book?: Hex;
  fromBlock: number;
  tokens?: { address: Hex; symbol: string; decimals: number }[];
}
export interface Publisher { role: Role; address: Hex }

export interface Query {
  chainId: number;
  table: ChainTable;
  publishers: Publisher[];
  broker?: Hex;
  cases?: { contract: Hex }[];
  onlyThese?: boolean;
  ledgerEntries?: Hex[];
  last?: Uint8Array;
  block?: number;
  allCases?: boolean;
}

export interface Session<R> {
  step(replies: Reply[]): Step<R>;
  cancel(): R;
}
export type Step<R> = { kind: 'need'; requests: Request[]; progress: Progress; partial: R } | { kind: 'done'; report: R };

export interface Request {
  id: string;
  via: 'node' | 'index';
  method: string;
  params: unknown[];
  every: boolean;
  final: boolean;
}
export interface Reply {
  id: string;
  source: string;
  result?: unknown;
  error?: { kind: 'timeout' | 'http' | 'rpc' | 'blocked'; text: string };
}
export interface Progress { stage: 'documents' | 'keys' | 'cases' | 'payouts'; done: number; total: null }

export interface Report {
  basis: Basis;
  overall: Verdict;
  notRead: number;
  alerts: Alert[];
  publishers: PublisherView[];
  cases: CaseView[];
  money: MoneyByToken[] | null;
  splits: SplitView[];
  consents: ConsentView[];
  failures: Failure[];
  export: Uint8Array;
}
export interface Basis {
  chainId: number; registry: Hex; book: Hex | null;
  block: number; blockHash: Hex; blockTime: number;
  settled: boolean;
  sources: { node: number; agreed: boolean; index: string | null };
}
export interface Failure {
  item: 'seat' | 'venue-code' | 'seated-log' | 'registry-log' | 'key-log' | 'block-time' | 'ledger-root';
  why: 'timeout' | 'error' | 'disagree' | 'index-down' | 'entry-missing';
  detail: { source: string; said: string }[];
  entry?: Hex; cases: string[];
}
export type AlertCode =
  | 'replace-awaits-consent' | 'consent-to-unplaced' | 'breach' | 'note-not-attached' | 'note-ran-out' | 'earlier-note' | 'breach-unreadable'
  | 'note-ends-soon' | 'segment-changes-soon' | 'term-ends-soon' | 'pending-with-fees' | 'held-for-you' | 'waiting-release' | 'changed-since-last'
  | 'replacement-dead';
export interface Alert {
  code: AlertCode; tone: 'bad' | 'warn' | 'quiet';
  args: Record<string, string>;
  goto?: { declaration?: Hex; client?: Hex; case?: string; split?: Hex };
}
export interface PublisherView { role: Role; address: Hex; answeredUnder?: Hex; declarations: DeclarationView[] }
export type DeadWhy = 'original-not-standing' | 'another-first' | 'no-consent';
export interface DeclarationView {
  id: Hex; act: 'referral' | 'dues';
  state: 'standing' | 'not-started' | 'term-over' | 'awaiting-consent' | 'replaced' | 'dead' | 'other-chain';
  why?: DeadWhy; replaces?: Hex; replacedBy?: Hex;
  broker?: Hex; from: number; until: number;
  schedule?: { bps: number; days?: number }[]; bps?: number;
  target: { kind: 'split'; fixed?: Row[] } | { kind: 'address'; address: Hex; hasCode: boolean | null };
  note: string | null;
  placed: Placed; clients: ClientView[];
}
export interface ConsentView {
  id: Hex; replaces: Hex; by: Hex; placed: Placed;
  state: 'in-effect' | 'by-unplaced' | 'no-effect' | 'not-asked';
  effective?: { block: number; time: number };
  why?: DeadWhy | 'by-cannot-replace' | 'not-the-broker';
}
export interface Placed { block: number; time: number; tx: Hex | null }
export interface Row { payee: Hex; bps: number }
export interface ClientView {
  note: Hex; client: Hex; placed: Placed;
  state: 'live' | 'no-effect' | 'ended' | 'behind-earlier-note';
  why?: 'declaration-not-standing' | 'declaration-replaced' | 'outside-term';
  segment: number | null; bps: number | null;
  segmentEnds: number | null; ends: number | null;
  cases: number;
}
export interface CaseView {
  key: string;
  contract: Hex; caseId: Hex; seat: number;
  judge: Hex; parties: Hex[] | null; covenant: Hex | null;
  seated: { block: number; time: number } | null; accepted: number | null;
  answer:
    | { ok: true; verdict: Verdict; reason?: Reason;
        cover?: { act: 'referral'; note: Hex; declaration: Hex; inForce: Hex; segment: number; bps: number } | { act: 'dues'; declaration: Hex; bps: number };
        credited?: Uint; due?: Uint }
    | { ok: false; reason: 'NO_LABEL' }
    | { notRead: Failure };
  mine: boolean;
  onRoster?: boolean | null;
  under?: Hex;
  destinations: ({ version: Hex; address: Hex } | { version: Hex; fixed: Row[] })[];
  registered: { address: Hex; hasCode: boolean | null; fixed: Row[] | null } | null;
  registeredVersion?: Hex;
  token: Hex | null;
  input: Uint8Array | null;
}
export interface MoneyByToken {
  token: Hex; symbol: string | null; decimals: number | null;
  due: Uint; pending: Uint; toWithdraw: Uint | null; toRelease: Uint | null;
  kept: Uint | null; paid: Uint | null; mismatched: Uint; undecided: Uint; casesLeftOut: number;
}
export interface SplitView {
  address: Hex; fixed: Row[]; rest: Hex; cases: string[];
  byToken: { token: Hex; toRelease: Uint | null; kept: Uint | null; paid: Uint | null; releaseCall: { to: Hex; data: Hex; minGas: number } | null }[];
}

export interface PrecheckQuery {
  chainId: number; table: ChainTable; publisher: Publisher;
  broker: Hex; note: Hex;
  /** Left out: every covenant this publisher has placed on this chain that names the venue is checked, a superseded one too, since a case can still be opened under it. */
  covenant?: Hex;
  venue: { contract: Hex } | { standard: Hex };
  /** Left out: the key now in office of a judge publisher, or of each judge on a guild's roster in force. An empty array is refused. */
  judges?: Hex[];
  parties: Hex[];
}
export type PrecheckSay = 'yes' | 'not-yet' | 'no' | 'unread' | 'after-deploy';
export interface PrecheckItem {
  item: 'venue-named' | 'my-note' | 'breach-visible' | 'no-earlier-note' | 'stable' | 'every-judge';
  pass: boolean | null;
  why?: 'split-absent' | 'earlier-seat' | 'not-covered' | 'not-settled' | 'one-key-only';
  args?: Record<string, string>;
}
export interface PrecheckReport {
  /** Over several covenants, the worst of their answers; each item likewise. */
  say: PrecheckSay;
  items: PrecheckItem[];
  /** Present when the query left out `covenant` or `judges`. The covenants checked, each with its own answer; empty where none names the venue; null while they are not read or could not be. */
  covenants?: { covenant: Hex; say: PrecheckSay; items: PrecheckItem[] }[] | null;
  /** Present when the query left out `covenant` or `judges`. The judges checked; empty where the guild has no roster in force; null while they are not read or could not be. */
  judges?: Hex[] | null;
  earlierNotes: { note: Hex; client: Hex }[];
  failures: Failure[];
  basis: Basis | null; export: Uint8Array;
}

export interface ConsentQuery { chainId: number; table: ChainTable; replaces: Hex; by: Hex; from?: Hex; publisher: Publisher }
export interface SegmentNow { segment: number; bps: number; ends: number | null }
export interface ConsentReport {
  allowed: boolean;
  why?: 'by-not-placed' | 'by-cannot-replace' | 'original-not-standing' | 'already-replaced' | 'already-consented' | 'not-the-broker';
  failures: Failure[];
  before: DeclarationView | null; after: DeclarationView | null;
  otherBroker: Hex | null;
  clients: { client: Hex; before: SegmentNow; after: SegmentNow | null; soon: boolean }[];
  lowers: number; loses: number;
  openCases: { key: string; beforeBps: number; afterBps: number | null }[];
  tx?: { chainId: number; to: Hex; value: '0'; data: Hex };
  document?: { text: string; word: Hex };
  basis: Basis | null;
}
