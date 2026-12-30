import test from 'node:test';
import assert from 'node:assert/strict';
import {randomUUID} from 'node:crypto';
import {Counts, retention} from './counts.mjs';

test('consenting guests, ordered stages, retries and anonymous totals after 30 days', () => {
  const sink = new Counts(), id = randomUUID(), other = randomUUID();
  assert.equal(sink.record(null), false);
  assert.equal(sink.record({stage:'load', id, guest:1}, 0), false);
  assert.equal(sink.record({stage:'buy', id}, 0), false);
  for (const stage of ['load', 'shop', 'buy', 'battle']) {
    assert.ok(sink.record({stage, id}, 0));
    assert.ok(sink.record({stage, id}, 1));
  }
  sink.record({stage:'load', id:other}, 2);
  assert.deepEqual(sink.report(), {
    load:{count:2, denominator:2}, shop:{count:1, denominator:2},
    buy:{count:1, denominator:1}, battle:{count:1, denominator:1}
  });
  const totals = sink.report();
  sink.expire(retention - 1);
  assert.equal(sink.visitors.size, 2);
  sink.expire(retention);
  assert.deepEqual([...sink.visitors.keys()], [other]);
  sink.expire(retention + 2);
  assert.equal(sink.visitors.size, 0);
  assert.deepEqual(sink.report(), totals);
});
