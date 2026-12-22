// Run with node crates/sync-server/test_progress.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const src = path.join(__dirname, 'src');
const ctx = vm.createContext({ escapeText: String, $: () => ({}), timeValue: at => Date.parse(at) || 0 });
vm.runInContext(fs.readFileSync(path.join(src, 'progress.js'), 'utf8'), ctx);
const now = new Date(2026, 11, 21, 14).getTime();
const at = minutes => new Date(now - minutes * 60000).toISOString();
const row = (id, fields = {}) => ({ customer: 'FilmAgentin', theater_id: id, status: 'review', ...fields });
const event = (id, action, actor, minutes) => ({
  e: { customer: 'FILMAGENTIN', theaterId: id, action, actor, at: at(minutes) }
});
function totals(rows, events = [], settings = new Map()) {
  return ctx.focusTotals(ctx.focusBaseline(rows), events, settings, now);
}

test('Focus excludes automatic and closed rows, counts unconfirmed AI decisions as remaining', () => {
  const assistant = { decision: 'accept', decided_by: 'assistant' };
  const t = totals([row('1', assistant), row('2', { ...assistant, confirmed: 1 }),
    row('3', { decision:'reject', decided_by:'person' }), row('4', {status:'auto'}),
    row('5', {status:'closed'}), row('6', {status:'none'}), row('7', {decision:'suggest'}),
    row('8', {customer:null})]);
  assert.equal(t.total, 4);
  assert.equal(t.imported, 2);
  assert.equal(t.remaining, 2);
});

test('Latest team action counts once across casing, retries, corrections and clears', () => {
  const events = [event('1','accept','A',12), event('1','accept','A',12),
    event('1','reject','B',10),event('2','clear','A',5)];
  const rows = [row('1'),row('2',{decision:'accept',decided_at:at(300)})];
  const t = totals(rows, events);
  assert.equal(t.done, 1);
  assert.equal(t.recent, 0);
  assert.equal(t.reviewers.length, 1);
  assert.equal(t.reviewers[0].name, 'B');
  assert.equal(t.reviewers[0].today, 1);
  assert.equal(t.customers[0].last, now-5*60000);
  assert.doesNotMatch(ctx.lastDecision(t.customers[0].last), /unknown/i);
});

test('Selection excludes other customers and older events cannot undo later imports', () => {
  const t = totals([row('1',{decision:'reject',decided_at:at(10)}),row('1',{customer:'Other'})],
    [event('1','clear','A',30)], new Map([['other',{included:0}]]));
  assert.equal(t.total, 1);
  assert.equal(t.imported, 1);
  assert.equal(t.remaining, 0);
});

test('Estimates use net completions and pause when activity stops', () => {
  const rows = ['1','2','3','4'].map(id=>row(id));
  const events = ['1','2','3'].map(id=>event(id,'accept','A',10));
  assert.equal(totals(rows, events).estimate, 20);
  assert.equal(ctx.focusTotals(ctx.focusBaseline(rows),events,new Map(),now+600000).estimate,null);
});
