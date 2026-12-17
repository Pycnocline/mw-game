// Run with the built module as the only argument. No browser, sockets or clocks.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';

assert.equal(process.argv.length, 3, 'Usage: node demo/check.mjs PATH_TO_WASM');
const wasm = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(wasm), [], 'factory must run offline');
const local = path => readFileSync(new URL(path, import.meta.url), 'utf8');
const {newIsland, topology, cell} = runInNewContext(
  local('island.js') + '\n;({newIsland, topology, cell})', {}, {filename: 'island.js'}
);
const fixture = JSON.parse(local('../fixtures/orders/gear-v1.json'));
const links = map => topology(map, true).links;
const preset = newIsland(true);
assert.equal(links(preset), 31);
assert.equal(topology(preset, false).links, 28);
assert.equal(links(newIsland(false)), 0);
for (const [x, z, broken] of [[-3,0,28], [0,-1,29], [0,0,27], [3,0,23], [4,0,7]]) {
  const k = cell(x,0,z);
  const block = preset.get(k);
  preset.delete(k);
  assert.equal(links(preset), broken, 'removed ' + k);
  preset.set(k, block);
  assert.equal(links(preset), 31, 'repaired ' + k);
}

// Adjacent machines cannot replace wiring or relay power to other cables.
const custom = newIsland(false);
['generator','press','assembler','warehouse'].forEach((type,x) => custom.set(cell(x,0,0), type));
assert.equal(links(custom), 16);
custom.set(cell(0,1,0), 'cable');
custom.set(cell(1,1,0), 'cable');
custom.set(cell(1,0,1), 'cable');
custom.set(cell(2,0,1), 'cable');
assert.equal(links(custom), 17);
console.log('PASS island connectivity, removal, repair and terminal isolation');

function factory() {
  const w = new WebAssembly.Instance(wasm).exports;
  const decoder = new TextDecoder('utf-8', {fatal:true});
  function dispatch(op, value = 0) {
    const status = w.dispatch(op, value);
    const bytes = new Uint8Array(w.memory.buffer, w.output_ptr(), w.output_len());
    const result = decoder.decode(bytes);
    assert.equal(status, 0, result);
    return result;
  }
  return {
    command: dispatch,
    view: () => JSON.parse(dispatch(0)),
    save: () => dispatch(7),
    load(text) {
      const bytes = new TextEncoder().encode(text);
      assert.ok(bytes.length <= w.input_limit());
      // First access can initialize the instance and grow its linear memory.
      const ptr = w.input_ptr();
      new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
      dispatch(8, bytes.length);
    }
  };
}

function replay(name, segmented) {
  const test = fixture.cases.find(c => c.name === name);
  // Give the assembler a dedicated feed so removing the press branch matches
  // the reference fixture's press-only outage. Keep the original pipe paths.
  let map = newIsland(true);
  for (let x = -3; x <= 0; x++) map.delete(cell(x,0,-1));
  for (let x = -4; x <= 1; x++) map.set(cell(x,0,-2), 'cable');
  map.set(cell(-4,0,-1), 'cable');
  assert.equal(links(map), 31);

  let game = factory();
  game.command(2, links(map));
  game.command(3, 10000);
  assert.equal(game.view().orders[0].eta_ms, 1225000);
  const snapshots = [];
  for (const point of test.expected.checkpoints) {
    let delta = point.at_ms - game.view().now_ms;
    while (delta > 0) {
      const step = segmented ? Math.min(delta, 733) : delta;
      game.command(1, step);
      delta -= step;
    }
    // The engine gets only the current connections, never a command schedule.
    if (name === 'pause_mid_batch' && point.at_ms === 305000) {
      map.delete(cell(-3,0,0));
      assert.equal(links(map), 30);
      game.command(2, links(map));
      if (segmented) {
        const before = game.view();
        const save = game.save();
        const blocks = JSON.stringify([...map]);
        game = factory();
        map = new Map(JSON.parse(blocks));
        game.load(save);
        assert.equal(game.view().links, links(map));
        assert.deepEqual(game.view(), before);
        assert.throws(() => game.load('{'));
        assert.equal(game.save(), save, 'invalid save changed the factory');
      }
    }
    if (name === 'pause_mid_batch' && point.at_ms === 395000) {
      assert.equal(game.view().orders[0].eta_ms, null, 'future repair leaked into ETA');
      map.set(cell(-3,0,0), 'cable');
      game.command(2, links(map));
    }
    const state = game.view();
    const order = state.orders[0];
    const pressed = state.in_transit + state.waiting + state.assembling + state.delivered;
    assert.equal(state.raw + state.pressing + pressed, 20000);
    assert.equal(state.stock, order.delivered);
    assert.deepEqual({
      at_ms: state.now_ms, pressed, in_transit: state.in_transit, waiting: state.waiting,
      assembling: state.assembling, delivered: state.delivered, pressing: state.pressing,
      press_progress_ms: state.press_progress_ms, press_powered: !!(state.links & 1),
      eta_ms: order.eta_ms, blocked_reason: order.blocked_reason
    }, point, name + ' at ' + point.at_ms);
    snapshots.push(game.save());
  }
  const order = game.view().orders[0];
  assert.equal(order.status, 'complete');
  assert.equal(order.eta_ms, test.expected.completed_at_ms);
  assert.equal(order.delivered, 10000);
  return snapshots;
}

for (const name of ['continuous', 'pause_mid_batch']) {
  const direct = replay(name, false);
  assert.deepEqual(replay(name, true), direct);
  console.log('PASS', name, direct.length, 'checkpoints, 2 schedules');
}

// One 100-unit batch leaves the press at 10 s. Removing the pipe at 18 s
// freezes 8 s of travel. A repair at 68 s moves the projected finish to 87 s.
const line = factory();
line.command(2, links(preset));
line.command(3, 100);
line.command(1, 18000);
preset.delete(cell(0,0,0));
line.command(2, links(preset));
line.command(1, 50000);
assert.equal(line.view().blocked_reason, 'pipe_broken');
assert.deepEqual(line.view().transit_progress_ms, [8000]);
preset.set(cell(0,0,0), 'pipe');
line.command(2, links(preset));
assert.equal(line.view().orders[0].eta_ms, 87000);
line.command(1, 8000);
preset.delete(cell(3,0,0));
line.command(2, links(preset));
line.command(1, 14000);
assert.equal(line.view().blocked_reason, 'output_broken');
assert.equal(line.view().stock, 0);
assert.equal(line.view().assembling, 100);
preset.set(cell(3,0,0), 'pipe');
line.command(2, links(preset));
assert.equal(line.view().stock, 100);
assert.equal(line.view().orders[0].eta_ms, 90000);
line.command(6, 0);
line.command(1, 10000);
assert.equal(line.view().stock, 0);
assert.equal(line.view().collected, 100);
console.log('PASS pipe interruption, held output and single delivery');

// The preset's main switch, in contrast to the press-only fixture, also
// pauses the assembler. The 90 s stall shifts the whole 1,225 s schedule.
const switched = factory();
switched.command(2, links(preset));
switched.command(3, 10000);
switched.command(1, 305000);
switched.command(2, topology(preset, false).links);
switched.command(1, 90000);
const paused = switched.view();
assert.equal(paused.orders[0].eta_ms, null);
assert.equal(paused.press_progress_ms, 5000);
assert.equal(paused.assembly_progress_ms, 4000);
assert.equal(paused.delivered, 2300);
switched.command(2, links(preset));
assert.equal(switched.view().orders[0].eta_ms, 1315000);
switched.command(1, 920000);
assert.equal(switched.view().stock, 10000);
console.log('PASS shared generator pauses both machines');
