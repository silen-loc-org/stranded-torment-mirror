// Hex grid math for a pointy-top, odd-row-offset board.
//
// Columns run left to right with a spacing of 1; rows run toward the camera
// with a spacing of sqrt(3)/2. Odd rows are shifted half a column to the right,
// which is the same layout the original prototype used.
//
// The board is wider than it is deep so the two sides face each other across
// it: heroines advance from the left edge, the Torment holds the right.

export const COLUMNS = 13;
export const ROWS = 10;
export const ROW_SPACING = Math.sqrt(3) / 2;
export const TILE_RADIUS = 0.55;

export function makeHex(column, row) {
  if (!Number.isInteger(column) || !Number.isInteger(row)) return null;
  if (column < 0 || column >= COLUMNS || row < 0 || row >= ROWS) return null;
  return { column, row };
}

export function sameHex(a, b) {
  return Boolean(a && b) && a.column === b.column && a.row === b.row;
}

export function key(hex) {
  return `${hex.column},${hex.row}`;
}

export function fromKey(value) {
  const [column, row] = value.split(',').map(Number);
  return { column, row };
}

export function center(hex) {
  return {
    x: hex.column + (hex.row % 2) * 0.5 - ((COLUMNS - 1) * 0.5 + 0.25),
    z: hex.row * ROW_SPACING - ((ROWS - 1) * 0.5) * ROW_SPACING,
  };
}

export function allHexes() {
  const result = [];
  for (let row = 0; row < ROWS; row += 1) {
    for (let column = 0; column < COLUMNS; column += 1) {
      result.push({ column, row });
    }
  }
  return result;
}

const DIRECTIONS = [
  [1, -1, 0],
  [1, 0, -1],
  [0, 1, -1],
  [-1, 1, 0],
  [-1, 0, 1],
  [0, -1, 1],
];

function toCube(hex) {
  const x = hex.column - (hex.row - (hex.row & 1)) / 2;
  const z = hex.row;
  return { x, y: -x - z, z };
}

function fromCube(x, y, z) {
  if (z < 0 || z >= ROWS) return null;
  const column = x + (z - (z & 1)) / 2;
  return makeHex(column, z);
}

export function distance(a, b) {
  const left = toCube(a);
  const right = toCube(b);
  return Math.max(
    Math.abs(left.x - right.x),
    Math.abs(left.y - right.y),
    Math.abs(left.z - right.z),
  );
}

export function neighbors(hex) {
  const cube = toCube(hex);
  const result = [];
  for (const [dx, dy, dz] of DIRECTIONS) {
    const next = fromCube(cube.x + dx, cube.y + dy, cube.z + dz);
    if (next) result.push(next);
  }
  return result;
}

function cubeRound(x, y, z) {
  let rx = Math.round(x);
  let ry = Math.round(y);
  let rz = Math.round(z);
  const dx = Math.abs(rx - x);
  const dy = Math.abs(ry - y);
  const dz = Math.abs(rz - z);
  if (dx > dy && dx > dz) rx = -ry - rz;
  else if (dy > dz) ry = -rx - rz;
  else rz = -rx - ry;
  return { x: rx, y: ry, z: rz };
}

/** Every board cell crossed by the straight line between two hexes. */
export function line(from, to) {
  const steps = distance(from, to);
  if (steps === 0) return [{ ...from }];
  const a = toCube(from);
  const b = toCube(to);
  const cells = [];
  for (let index = 0; index <= steps; index += 1) {
    const t = index / steps;
    const rounded = cubeRound(
      a.x + (b.x - a.x) * t,
      a.y + (b.y - a.y) * t,
      a.z + (b.z - a.z) * t,
    );
    const cell = fromCube(rounded.x, rounded.y, rounded.z);
    if (cell) cells.push(cell);
  }
  return cells;
}

/** Nearest board hex under a world-space point on the ground plane. */
export function hexFromPoint(x, z, tolerance = 0.58) {
  let best = null;
  let bestDistance = Infinity;
  for (const cell of allHexes()) {
    const point = center(cell);
    const dx = x - point.x;
    const dz = z - point.z;
    const squared = dx * dx + dz * dz;
    if (squared < bestDistance) {
      bestDistance = squared;
      best = cell;
    }
  }
  return bestDistance <= tolerance * tolerance ? best : null;
}
