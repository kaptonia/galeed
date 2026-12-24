# galeed-read

The reading library of `galeed.payout/1` for a web page: one WebAssembly file, one JavaScript module and its type declarations. It opens no connection. It names what to fetch, the page fetches it and hands the answers back unchanged, and the library gives the verdicts, the alerts and the sums with the same code the desktop runs.

Build it with `cargo run --release -p galeed-read --bin read-lib -- <folder>`. The folder then holds `galeed-read.wasm`, `galeed-read.js`, `galeed-read.d.ts` and `SHA256SUMS`. The build maps every local path out of the file and stops if one is left in it. To build by hand, set `CARGO_ENCODED_RUSTFLAGS` to what `read-lib --flags <target folder>` prints, run `cargo build --release --locked -p galeed-read --lib --target wasm32-unknown-unknown`, and give the file as the second word: `read-lib <folder> <built.wasm>`.

```js
import { load } from './galeed-read.js';
const lib = await load(await (await fetch('galeed-read.wasm')).arrayBuffer());
const session = lib.open({ chainId: 1, table, publishers: [{ role: 'judge', address }], broker });
let step = session.step([]);
while (step.kind === 'need') step = session.step(await fetchAll(step.requests));
```

- `table` is the chain's row of the constants table: the registry, the first block, the tokens, and the succession book where it is not the family's own.
- A request with `every` true goes to each node and each answer comes back with the address it came from; the library compares them. One with `via: 'index'` goes to the log index. One with `final` true has an answer that never changes and may be kept.
- `run` answers the law's corpus commands offline: a file in, the exit code and the bytes out.
- An item that could not be read is named in `failures` and in its case; no verdict is given for it.
