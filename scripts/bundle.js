// Build a deployable dist/: one minified JS bundle with Three.js inlined, the
// transformed index.html, stylesheet, and all assets.

import { cp, mkdir, readFile, readdir, rm, stat, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';

import { CASTLE_TEXTURE_DIR, GROUND_TEXTURE, HERO_MODEL_DIR, HERO_MODEL_FILES, MODEL_DIR, MODEL_FILES, PLATFORM_TEXTURE, VILLAGE_WATER_TEXTURE } from '../src/assets.js';
import { CARDS, CHARACTERS } from '../src/catalog.js';

const root = resolve(import.meta.dir, '..');
const dist = join(root, 'dist');

await rm(dist, { recursive: true, force: true });
await mkdir(dist, { recursive: true });

// The browser normally resolves Three.js through index.html's import map.
// When bundling, resolve the same specifiers to the vendored files instead.
const vendoredThree = {
  name: 'vendored-three',
  setup(build) {
    build.onResolve({ filter: /^three$/ }, () => ({
      path: join(root, 'vendor', 'three.module.js'),
    }));
    build.onResolve({ filter: /^three\/addons\// }, (args) => ({
      path: join(root, 'vendor', 'addons', args.path.slice('three/addons/'.length)),
    }));
  },
};

const result = await Bun.build({
  entrypoints: [join(root, 'src', 'main.js')],
  outdir: dist,
  target: 'browser',
  format: 'esm',
  minify: true,
  sourcemap: 'none',
  naming: 'app.js',
  plugins: [vendoredThree],
});

if (!result.success) {
  for (const log of result.logs) console.error(log);
  process.exit(1);
}

const sourceHtml = await readFile(join(root, 'index.html'), 'utf8');
const bundledHtml = sourceHtml
  .replace(/\s*<script type="importmap">[\s\S]*?<\/script>/, '')
  .replace(
    '<script type="module" src="src/main.js"></script>',
    '<script type="module" src="./app.js"></script>',
  );

if (bundledHtml.includes('importmap') || bundledHtml.includes('src/main.js')) {
  throw new Error('index.html was not rewritten for the bundle');
}

await writeFile(join(dist, 'index.html'), bundledHtml);
await cp(join(root, 'styles.css'), join(dist, 'styles.css'));

// Ship only the art the game actually references, rather than the whole kit.
// The wood, stone and metal kit textures come along with the models. The ground
// maps are painted at load time, so only the pond still needs a file.
const usedAssets = new Set([
  GROUND_TEXTURE,
  PLATFORM_TEXTURE,
  VILLAGE_WATER_TEXTURE,
  ...Object.values(CHARACTERS)
    .map((character) => character.portrait)
    .filter(Boolean),
  ...CARDS.map((card) => card.icon),
  ...Object.values(MODEL_FILES).map((file) => MODEL_DIR + file),
  ...Object.values(HERO_MODEL_FILES).map((file) => HERO_MODEL_DIR + file),
]);
for (const file of await readdir(join(root, CASTLE_TEXTURE_DIR))) {
  if (/\.(png|jpe?g|webp)$/i.test(file)) {
    usedAssets.add(`${CASTLE_TEXTURE_DIR}/${file}`);
  }
}

for (const asset of usedAssets) {
  const destination = join(dist, asset);
  await mkdir(dirname(destination), { recursive: true });
  await cp(join(root, asset), destination);
}

const bundle = await stat(join(dist, 'app.js'));
console.log(
  `Bundled the game into dist/ (app.js ${(bundle.size / 1024 / 1024).toFixed(1)} MB, ${usedAssets.size} assets).`,
);
console.log('Preview it with: bun run serve:dist');
