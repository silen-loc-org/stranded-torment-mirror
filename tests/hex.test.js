import { test } from 'bun:test';
import assert from 'node:assert/strict';

import * as hex from '../src/hex.js';

test('the board is thirteen columns by ten rows', () => {
  assert.equal(hex.allHexes().length, 130);
  assert.equal(hex.makeHex(13, 0), null);
  assert.equal(hex.makeHex(0, 10), null);
  assert.deepEqual(hex.makeHex(2, 3), { column: 2, row: 3 });
});

test('each hex has six neighbours and distance is symmetric', () => {
  for (const cell of hex.allHexes()) {
    assert.ok(hex.neighbors(cell).length <= 6);
  }
  const a = { column: 2, row: 8 };
  const b = { column: 4, row: 5 };
  assert.equal(hex.distance(a, b), 4);
  assert.equal(hex.distance(b, a), 4);
  assert.equal(hex.distance(a, a), 0);
});

test('a line crosses every cell between two hexes', () => {
  const cells = hex.line({ column: 2, row: 8 }, { column: 2, row: 5 });
  assert.deepEqual(cells, [
    { column: 2, row: 8 },
    { column: 2, row: 7 },
    { column: 2, row: 6 },
    { column: 2, row: 5 },
  ]);
});

test('row centers follow the odd-row offset layout', () => {
  const even = hex.center({ column: 0, row: 0 });
  assert.equal(even.x, -6.25);
  assert.ok(Math.abs(even.z + 3.8971143170299736) < 1e-9);
  const odd = hex.center({ column: 0, row: 1 });
  assert.equal(odd.x, -5.75);
  assert.ok(Math.abs(odd.z + 3.031088913245535) < 1e-9);
});

test('a point converts back to its hex and outside points do not', () => {
  const cell = { column: 4, row: 6 };
  const point = hex.center(cell);
  assert.deepEqual(hex.hexFromPoint(point.x, point.z), cell);
  assert.equal(hex.hexFromPoint(20, 20), null);
});
