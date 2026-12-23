import test from 'node:test';
import assert from 'node:assert/strict';
import { parseConfigConflict } from '../src/settings/config-conflicts.js';

test('conflict details accept only actionable fields and retain the current snapshot', () => {
  const value = { keys: ['edge'], current: { revision: 2, edge: 'top' } };
  assert.deepEqual(parseConfigConflict('BOOKI_CONFIG_CONFLICT:' + JSON.stringify(value)), value);
  assert.equal(parseConfigConflict('disk full'), null);
  assert.equal(parseConfigConflict('BOOKI_CONFIG_CONFLICT:broken'), null);
  assert.equal(parseConfigConflict('BOOKI_CONFIG_CONFLICT:{"keys":["revision"],"current":{"revision":2}}'), null);
});

test('autosave drains newer typing after a slow write and retains failed drafts for retry', async () => {
  const { createDraftSaver } = await import('../src/dock/draft-saver.js');
  const values = []; let release, fail = false;
  const saver = createDraftSaver(async (value) => {
    if (fail) return false;
    values.push(value);
    if (value === 'first') await new Promise((resolve) => { release = resolve; });
    return true;
  }, () => {}, 10000);
  saver.change('first'); const first = saver.flush();
  saver.change('newer'); release(); assert.equal(await first, true);
  assert.deepEqual(values, ['first', 'newer']);
  fail = true; saver.change('retry me'); assert.equal(await saver.flush(), false);
  fail = false; assert.equal(await saver.flush(), true);
  assert.equal(values.at(-1), 'retry me'); saver.cancelTimer();
});

test('newer note text is saved when its debounce joined an earlier failed write', async () => {
  const { createDraftSaver } = await import('../src/dock/draft-saver.js');
  let failFirst;
  const values = [];
  const saver = createDraftSaver((value) => {
    values.push(value);
    return value === 'first' ? new Promise((_, reject) => { failFirst = reject; }) : Promise.resolve(true);
  }, () => {}, 10000);
  saver.change('first'); const pending = saver.flush();
  saver.change('newer'); assert.equal(saver.flush(), pending);
  failFirst(new Error('temporary write failure'));
  assert.equal(await pending, true);
  assert.deepEqual(values, ['first', 'newer']);
  saver.cancelTimer();
});
