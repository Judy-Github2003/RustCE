// Node 20+: node tests/mcp.mjs path/to/rustce
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { createInterface } from 'node:readline';

assert.equal(process.argv.length, 3, 'usage: node tests/mcp.mjs <rustce executable>');
const server = spawn(resolve(process.argv[2]), ['mcp'], {
  env: process.platform === 'win32' ? { SystemRoot: process.env.SystemRoot } : {},
  stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true,
  timeout: 20_000, killSignal: 'SIGKILL',
});
const closed = new Promise(done => server.once('close', (code, signal) => done({ code, signal })));
let failure;
server.once('error', error => { failure = error; });
server.stdin.on('error', error => { failure ??= error; });
const lines = createInterface({ input: server.stdout, crlfDelay: Infinity })[Symbol.asyncIterator]();
let sequence = 0;
let rejected = 0;

function send(message) {
  if (failure) throw failure;
  server.stdin.write(JSON.stringify({ jsonrpc: '2.0', ...message }) + '\n');
}

async function request(method, params, expectFailure = false) {
  const id = ++sequence;
  const context = method + ' ' + (params.name ?? '') + ' #' + id;
  send({ id, method, params });
  for (;;) {
    const line = await lines.next();
    if (failure) throw failure;
    assert(!line.done, context + ': server closed the pipe or timed out');
    const reply = JSON.parse(line.value);
    assert.equal(reply.jsonrpc, '2.0');
    if (!Object.hasOwn(reply, 'id') && reply.method?.startsWith('notifications/')) continue;
    assert.equal(reply.id, id, context);
    assert.notEqual(Object.hasOwn(reply, 'result'), Object.hasOwn(reply, 'error'), context);
    if (Object.hasOwn(reply, 'error')) {
      assert(Number.isInteger(reply.error.code) && typeof reply.error.message === 'string', context);
      assert.notEqual(reply.error.code, -32603, context + ': internal server error');
    }
    const failed = Boolean(reply.error) || reply.result?.isError === true;
    assert.equal(failed, expectFailure, context + ': ' + JSON.stringify(reply));
    if (failed) rejected++;
    return reply.result;
  }
}

async function call(name, args) {
  const result = await request('tools/call', { name, arguments: args });
  assert(result.structuredContent && typeof result.structuredContent === 'object', name);
  return result.structuredContent;
}

try {
  const protocolVersion = '2025-11-25';
  const hello = await request('initialize', {
    protocolVersion, capabilities: {}, clientInfo: { name: 'smoke-test', version: '1.0.0' },
  });
  assert.equal(hello.protocolVersion, protocolVersion);
  assert(hello.capabilities.tools);
  send({ method: 'notifications/initialized' });

  const { tools, nextCursor } = await request('tools/list', {});
  assert(!nextCursor);
  assert.deepEqual(tools.map(t => t.name).sort(), [
    'changes', 'decode', 'diff', 'inspect', 'labels_export', 'labels_import', 'scan', 'status', 'timeline', 'view',
  ]);
  for (const t of tools) {
    assert.equal(t.annotations?.readOnlyHint, true, t.name);
    assert.notEqual(t.annotations.destructiveHint, true, t.name);
  }

  const status = await call('status', {});
  assert.equal(status.version, '0.1.0');
  const query = {
    frames: [[7, 3, 5], [9, 2, 8], [7, 3, 9]],
    rules: [{ op: 'increased' }, { op: 'same_as_first' }],
  };
  const filtered = await call('scan', query);
  assert.deepEqual(filtered.counts, [3, 2, 1]);
  assert.deepEqual(filtered.indexes, [0]);
  assert.deepEqual(filtered.matches[0].history, [7, 9, 7]);

  const change = await call('changes', {
    key: 'id', before: [{ id: 4 }, { id: 5, n: 1 }], after: [{ id: 5, n: 2 }, { id: 6 }],
  });
  assert.deepEqual(change.removed, [4]);
  assert.deepEqual(change.added, [6]);
  assert.equal(change.updated[0].fields[0].after, 2);

  const start = { run: 'trial', op: 'measure', source: 'meter', step: 1, kind: 'read' };
  const end = { ...start, source: 'chart', step: 2, kind: 'plot' };
  const batch = { requiredSources: ['meter', 'chart'], events: [end, start] };
  const log = await call('timeline', batch);
  assert.equal(log.incomplete, 0);
  assert.deepEqual(log.operations[0].events.map(e => e.source), ['meter', 'chart']);

  const delta = await call('diff', { before: '10 20 30', after: '10 21 31' });
  assert.deepEqual(delta.ranges, [{ offset: 1, length: 2 }]);
  const sample = await call('view', { hex: '00 51 52 00', offset: 1, length: 2 });
  const selected = await call('inspect', {hex:'ff 01 02', offset:1, endian:'little'});
  assert.equal(selected.values.u16, 513);
  assert.equal(selected.unavailable.i32, 'too few bytes');
  assert.equal(sample.rows[0].ascii, 'QR');
  const record = { hex: '03 02', endian: 'little', fields: [{ name: 'n', type: 'u16', offset: 0 }] };
  assert.deepEqual((await call('decode', record)).values, { n: 515 });

  const labels = ['A', 'B'];
  const { xml } = await call('labels_export', { labels });
  assert.equal(typeof xml, 'string');
  assert.deepEqual((await call('labels_import', { xml })).labels, labels);
  const invalid = xml.replace(/<\/[^>]+>\s*$/, '<LuaScript/>$&');
  assert.notEqual(invalid, xml);
  await request('unknown/method', {}, true);
  for (const [name, args] of [
    ['missing_tool', {}],
    ['view', { hex: '00', path: 'unused.bin' }],
    ['labels_import', { xml: invalid }],
    ['scan', { ...query, rules: [] }],
    ['timeline', { ...batch, events: [start, start] }],
    ['decode', { ...record, hex: '03' }],
  ]) {
    await request('tools/call', { name, arguments: args }, true);
  }

  // The same session must remain usable after rejecting invalid requests.
  assert.deepEqual(await call('scan', query), filtered);
  server.stdin.end();
  assert.deepEqual(await closed, { code: 0, signal: null });
  console.log('MCP smoke test passed: 10 tools, ' + rejected + ' rejected requests, recovery and clean exit.');
} finally {
  if (server.exitCode === null && server.signalCode === null) server.kill('SIGKILL');
}
