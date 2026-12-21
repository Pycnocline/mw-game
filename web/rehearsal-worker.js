// 在后台线程跑预演模块（apps/mw-rehearsal-web）。收到快照、改动和时长，回传概况。
const SLICE_MS = 60000;
const STEP_MS = 50;

async function load(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error("这个网关没有预演模块");
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  return instance.exports;
}

function caller(x) {
  const out = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.rh_out_ptr(), x.rh_out_len()));
  const check = ok => { if (!ok) throw new Error(out()); };
  const put = bytes => {
    const at = x.rh_alloc(bytes.length);
    new Uint8Array(x.memory.buffer).set(bytes, at);
  };
  return { out, check, put };
}

onmessage = async ({ data: { wasm, snapshot, changes, ms } }) => {
  try {
    const x = await load(wasm);
    const { out, check, put } = caller(x);
    put(new Uint8Array(snapshot));
    check(x.rh_load());
    const report = () => { check(x.rh_report()); return JSON.parse(out()); };
    const start = report();
    const refused = [];
    for (const change of changes) {
      put(new TextEncoder().encode(JSON.stringify(change)));
      if (!x.rh_change()) refused.push({ change, reason: out() });
    }
    for (let done = 0; done < ms; done += SLICE_MS) {
      check(x.rh_run(Math.min(SLICE_MS, ms - done), STEP_MS));
      postMessage({ progress: Math.min(1, (done + SLICE_MS) / ms) });
    }
    postMessage({ start, end: report(), refused });
  } catch (error) {
    postMessage({ error: String(error.message || error) });
  }
};
