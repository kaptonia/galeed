const RUNS = { 'read-doc': 0, 'read-body': 1, verdict: 2, overall: 3 };
const ASK = 9;
const enc = new TextEncoder();
const dec = new TextDecoder();

const bytes = (t) => (typeof t === 'string' ? enc.encode(t) : t);

const dressed = (r) => {
  if (!r) return r;
  if (typeof r.export === 'string') r.export = enc.encode(r.export);
  for (const c of r.cases ?? []) c.input = c.input === null ? null : enc.encode(c.input);
  return r;
};

const plain = (q) => {
  const out = { ...q };
  if (q.last) out.last = dec.decode(q.last);
  return JSON.stringify(out, (_, v) => (v === undefined ? undefined : v));
};

export async function load(wasm) {
  const { instance } = await WebAssembly.instantiate(wasm, {});
  const x = instance.exports;

  const call = (command, input) => {
    const p = x.room(input.length);
    new Uint8Array(x.memory.buffer, p, input.length).set(input);
    const r = x.call(command) >>> 0;
    const head = new DataView(x.memory.buffer, r, 8);
    const [exit, n] = [head.getUint32(0, true), head.getUint32(4, true)];
    const stdout = new Uint8Array(x.memory.buffer, r + 8, n).slice();
    return { exit, stdout };
  };

  const ask = (text) => {
    const { exit, stdout } = call(ASK, enc.encode(text));
    if (exit !== 0) throw new TypeError('galeed-read: the question is outside its form');
    return JSON.parse(dec.decode(stdout));
  };

  const session = (kind, query) => {
    const at = ask(`{"do":"start","kind":"${kind}","query":${plain(query)}}`);
    let open = true;
    return {
      step(replies) {
        const rows = replies.map((r) => ({ id: r.id, source: r.source, ...(r.error ? { error: r.error } : { result: JSON.stringify(r.result ?? null) }) }));
        const got = ask(JSON.stringify({ do: 'step', session: at, replies: rows }));
        if (got.kind === 'need') return { ...got, partial: dressed(got.partial) };
        if (open) ask(JSON.stringify({ do: 'close', session: at }));
        open = false;
        return { kind: 'done', report: dressed(got.report) };
      },
      cancel() {
        open = false;
        return dressed(ask(JSON.stringify({ do: 'cancel', session: at })));
      },
    };
  };

  return {
    about: () => ask('{"do":"about"}'),
    run(command, file) {
      if (!(command in RUNS)) throw new TypeError('galeed-read: no such command');
      return call(RUNS[command], bytes(file));
    },
    open: (q) => session('open', q),
    precheck: (q) => session('precheck', q),
    consent: (q) => session('consent', q),
  };
}
