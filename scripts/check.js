// Bundle every browser module once to catch syntax and import errors.
// The two Three.js specifiers are resolved by the browser import map, so they
// are marked external here.

import { rm } from 'node:fs/promises';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

const outdir = join(tmpdir(), 'torment-build-check');
await rm(outdir, { recursive: true, force: true });

const result = await Bun.build({
  entrypoints: ['./src/main.js'],
  target: 'browser',
  outdir,
  external: ['three', 'three/addons/loaders/GLTFLoader.js'],
  minify: false,
  sourcemap: 'none',
});

if (!result.success) {
  for (const log of result.logs) console.error(log);
  process.exit(1);
}

await rm(outdir, { recursive: true, force: true });
console.log('All game modules bundle cleanly.');
