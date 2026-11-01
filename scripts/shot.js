#!/usr/bin/env bun
// Screenshot and smoke-test harness for Torment.
//
// Boots the dev server (unless one is already running), drives the game through
// window.torment, writes a PNG, and reports console errors, page errors and
// failed requests. This is the fast loop for checking a visual change:
//
//   bun scripts/shot.js                      # the title screen -> shots/menu.png
//   bun scripts/shot.js village              # the village       -> shots/village.png
//   bun scripts/shot.js shop                 # the market panel  -> shots/shop.png
//   bun scripts/shot.js battle               # the gate battle   -> shots/battle.png
//   bun scripts/shot.js models               # every GLB -> shots/models.png
//   bun scripts/shot.js battle --headed --scale 2
//
// Watch mode: `bun --watch scripts/shot.js village`.

import { spawn } from 'node:child_process';
import { mkdir } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { chromium } from 'playwright';

const root = resolve(import.meta.dir, '..');
const options = parseArgs(process.argv.slice(2));
const baseUrl = `http://${options.host}:${options.port}`;
const outputPaths = [];

const scenarioPaths = {
  menu: { path: '/', waitFor: 'game' },
  models: { path: '/tools/model-gallery.html', waitFor: 'gallery' },
};

const scenario = options.scenario.toLowerCase();
const scenarioSlug = scenario.replace(/[^a-z0-9]+/g, '-');
const basePath = scenarioPaths[scenario]?.path ?? '/';
const waitTarget = scenarioPaths[scenario]?.waitFor ?? 'game';

const server = await ensureServer();
const browser = await chromium.launch({
  headless: !options.headed,
  args: [
    // Software WebGL: produces the same image on a headless CI box as on a
    // desktop, and still exercises the real Three.js renderer.
    '--use-angle=swiftshader',
    '--enable-unsafe-swiftshader',
    '--ignore-gpu-blocklist',
    '--disable-dev-shm-usage',
    '--hide-scrollbars',
  ],
});

const diagnostics = { console: [], errors: [], failedRequests: [] };
let exitCode = 0;

try {
  const context = await browser.newContext({
    viewport: { width: options.width, height: options.height },
    deviceScaleFactor: options.scale,
  });
  const page = await context.newPage();

  page.on('console', (message) => {
    const type = message.type();
    if (type === 'error' || type === 'warning') {
      diagnostics.console.push(`[${type}] ${message.text()}`);
    }
  });
  page.on('pageerror', (error) => diagnostics.errors.push(error.message));
  page.on('requestfailed', (request) => {
    const reason = request.failure()?.errorText ?? 'unknown';
    // Chromium cancels a pending favicon request when the page closes.
    if (!reason.includes('ERR_ABORTED')) {
      diagnostics.failedRequests.push(`${request.url()} — ${reason}`);
    }
  });

  const url = new URL(options.url ?? basePath, baseUrl);
  if (waitTarget === 'game' && !url.searchParams.has('seed')) {
    url.searchParams.set('seed', String(options.seed));
  }

  await page.goto(url.href, { waitUntil: 'domcontentloaded' });

  if (waitTarget === 'gallery') {
    await page.waitForFunction(() => window.__gallery?.ready === true, null, {
      timeout: options.timeout,
    });
  } else {
    await page.waitForFunction(() => window.torment?.ready === true, null, {
      timeout: options.timeout,
    });
    await page.evaluate(() => document.fonts.ready);
    await runScenario(page);
  }

  if (options.eval) await page.evaluate(options.eval);

  await page.waitForTimeout(options.wait);

  const paths = options.out
    ? options.frames > 1
      ? withFrameSuffix(options.out, options.frames)
      : [options.out]
    : framesOutputPaths(scenarioSlug, options.frames);
  await mkdir(dirname(resolve(root, paths[0])), { recursive: true });

  for (const [index, path] of paths.entries()) {
    if (index > 0) await page.waitForTimeout(options.every);
    await page.screenshot({
      path: resolve(root, path),
      fullPage: options.full,
    });
    outputPaths.push(resolve(root, path));
  }

  const summary = await page.evaluate(readSummary);
  report({ summary, diagnostics, options });

  if (diagnostics.errors.length > 0 || diagnostics.failedRequests.length > 0) exitCode = 1;
  if (options.strict && diagnostics.console.some((line) => line.startsWith('[error]'))) {
    exitCode = 1;
  }
} catch (error) {
  diagnostics.errors.push(String(error?.stack ?? error));
  exitCode = 1;
  try {
    const page = browser.contexts()[0]?.pages()[0];
    if (page) {
      const fallback = resolve(root, 'shots', `${scenarioSlug}-failed.png`);
      await mkdir(dirname(fallback), { recursive: true });
      await page.screenshot({ path: fallback });
      outputPaths.push(fallback);
    }
  } catch {
    // The page may already be gone; the original error is the useful one.
  }
  report({ summary: null, diagnostics, options });
} finally {
  await browser.close();
  if (server.child) server.child.kill();
}

process.exit(exitCode);

// ------------------------------------------------------------------ helpers

async function runScenario(page) {
  if (scenario === 'menu' || scenario === 'models') return;

  // The village panels, opened over a full campaign so the market and hall
  // have something to show.
  if (['village', 'shop', 'hall', 'save', 'load'].includes(scenario)) {
    // The market shows what is still for sale, so only the shop leaves cards unbought.
    await page.evaluate(`(${setUpCampaign.toString()})(${scenario !== 'shop'})`);
    if (scenario !== 'village') {
      await page.evaluate((kind) => window.torment.open(kind), scenario);
    }
    return;
  }

  if (scenario === 'battle') {
    await page.evaluate(`(${setUpCampaign.toString()})(true); window.torment.start(0);`);
    await waitForPlayerTurn(page);
    return;
  }

  if (scenario === 'result') {
    await page.evaluate(`(${setUpCampaign.toString()})(true); window.torment.start(0);`);
    await waitForPlayerTurn(page);
    await page.evaluate(() => {
      const session = window.torment.session;
      for (const unit of session.battle.units) {
        if (unit.team === 'torment') unit.health = 0;
      }
      session.battle.outcome = 'victory';
      session.settle();
      window.torment.refresh();
    });
    return;
  }

  throw new Error(
    `Unknown scenario "${options.scenario}". Try menu, village, shop, hall, save, battle, result, or models.`,
  );
}

/**
 * A new game with the whole party recruited and every card bought. Gold and
 * honor are set directly so the panels show a realistic campaign.
 */
function setUpCampaign(buyAll) {
  const torment = window.torment;
  torment.transition({ type: 'newGame', starter: 'aislinn' });
  const profile = torment.session.profile;
  profile.honor = 1000;
  profile.gold = 1000;
  torment.transition({ type: 'recruit', heroine: 'finella' });
  torment.transition({ type: 'recruit', heroine: 'atlanta' });
  if (buyAll) {
    for (const card of torment.cards) {
      if (!profile.cards[card.heroine].includes(card.id)) {
        torment.transition({ type: 'buy', card: card.id });
      }
    }
  }
  profile.gold = 300;
}

async function waitForPlayerTurn(page) {
  await page.waitForFunction(
    () => {
      const session = window.torment?.session;
      if (!session) return false;
      return session.screen !== 'battle' || !session.needsEnemyTurn();
    },
    null,
    { timeout: options.timeout },
  );
  // Let entrance animations and the enemy turn settle before capturing.
  await page.waitForTimeout(500);
}

function readSummary() {
  const session = window.torment?.session;
  if (session) {
    const snapshot = session.snapshot();
    const battle = snapshot.battle;
    const current = battle?.units.find((unit) => unit.id === battle.current);
    return {
      kind: 'game',
      screen: snapshot.screen,
      encounter: battle?.name ?? null,
      round: battle?.round ?? null,
      turn: current ? `${current.name}${battle.isPlayerTurn ? ' (player)' : ''}` : null,
      hand: battle?.hand.length ?? null,
      health: battle
        ? battle.units
            .filter((unit) => unit.team === 'allies')
            .map((unit) => `${unit.name} ${unit.health}/${unit.maxHealth}`)
            .join(', ')
        : null,
      outcome: snapshot.outcome,
    };
  }
  if (window.__gallery) {
    return {
      kind: 'gallery',
      models: window.__gallery.total,
      errors: window.__gallery.errors.length,
    };
  }
  return null;
}

function report({ summary, diagnostics, options }) {
  if (!options.quiet) {
    const problems =
      diagnostics.errors.length +
      diagnostics.failedRequests.length +
      diagnostics.console.filter((line) => line.startsWith('[error]')).length;
    console.log(`\nshot: ${outputPaths.map((path) => path.replace(root + '/', '')).join(', ')}`);
    if (summary) {
      const parts = [summary.kind];
      if (summary.screen) parts.push(summary.screen);
      if (summary.encounter) parts.push(summary.encounter);
      if (summary.round) parts.push(`round ${summary.round}`);
      if (summary.turn) parts.push(summary.turn);
      if (summary.hand !== null && summary.hand !== undefined) parts.push(`${summary.hand} cards`);
      if (summary.health) parts.push(summary.health);
      if (summary.outcome) parts.push(summary.outcome);
      if (summary.kind === 'gallery') parts.push(`${summary.models} models`);
      console.log(`scene: ${parts.join(' · ')}`);
    }
    console.log(problems ? `diagnostics: ${problems} problem(s)` : 'diagnostics: clean');
    for (const line of diagnostics.console) console.log(`  ${line}`);
    for (const line of diagnostics.errors) console.log(`  [pageerror] ${line}`);
    for (const line of diagnostics.failedRequests) console.log(`  [requestfailed] ${line}`);
  }
}

function framesOutputPaths(slug, frames) {
  if (frames <= 1) return [join('shots', `${slug}.png`)];
  return withFrameSuffix(join('shots', `${slug}.png`), frames);
}

function withFrameSuffix(path, frames) {
  return Array.from({ length: frames }, (_, index) =>
    path.replace(/(\.png)?$/i, `-${String(index + 1).padStart(2, '0')}$1`),
  );
}

async function ensureServer() {
  if (await serverResponds(baseUrl)) return { child: null };
  if (!options.server) {
    throw new Error(`No server at ${baseUrl}. Start \`mise run dev\` or drop --no-server.`);
  }

  const child = spawn(process.execPath, ['scripts/serve.js'], {
    cwd: root,
    env: { ...process.env, HOST: options.host, PORT: String(options.port) },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let logs = '';
  child.stdout.on('data', (chunk) => (logs += chunk));
  child.stderr.on('data', (chunk) => (logs += chunk));
  child.on('exit', (code) => {
    if (code !== 0) logs += `\nserver exited with code ${code}`;
  });

  const deadline = Date.now() + 10_000;
  while (Date.now() < deadline) {
    if (await serverResponds(baseUrl)) return { child };
    if (child.exitCode !== null) break;
    await Bun.sleep(120);
  }

  child.kill();
  throw new Error(`Server did not start at ${baseUrl}.\n${logs.trim()}`);
}

async function serverResponds(url) {
  try {
    const response = await fetch(`${url}/index.html`, {
      signal: AbortSignal.timeout(1000),
    });
    return response.ok;
  } catch {
    return false;
  }
}

function parseArgs(argv) {
  const options = {
    scenario: 'menu',
    out: null,
    url: null,
    eval: null,
    width: 1440,
    height: 900,
    scale: 1,
    wait: 900,
    every: 600,
    frames: 1,
    timeout: 30_000,
    seed: 1234,
    host: process.env.HOST ?? '127.0.0.1',
    port: Number(process.env.PORT ?? 9999),
    headed: false,
    server: true,
    full: false,
    strict: false,
    quiet: false,
  };

  const aliases = {
    s: 'scenario',
    o: 'out',
    w: 'width',
    h: 'height',
    n: 'frames',
    e: 'eval',
    u: 'url',
  };
  const booleans = {
    headed: 'headed',
    full: 'full',
    strict: 'strict',
    quiet: 'quiet',
  };

  const args = [...argv];
  while (args.length > 0) {
    let arg = args.shift();
    if (!arg.startsWith('-')) {
      options.scenario = arg;
      continue;
    }
    arg = arg.replace(/^--?/, '');
    let value = null;
    const equals = arg.indexOf('=');
    if (equals !== -1) {
      value = arg.slice(equals + 1);
      arg = arg.slice(0, equals);
    }
    if (arg === 'help') {
      printHelp();
      process.exit(0);
    }
    if (arg === 'no-server') {
      options.server = false;
      continue;
    }
    if (arg in booleans) {
      options[booleans[arg]] = true;
      continue;
    }
    const key = aliases[arg] ?? arg;
    if (!(key in options)) {
      throw new Error(`Unknown option --${arg}. Try --help.`);
    }
    if (value === null) value = args.shift();
    if (value === undefined) throw new Error(`Missing value for --${arg}.`);
    if (['width', 'height', 'scale', 'wait', 'every', 'frames', 'timeout', 'seed', 'port'].includes(key)) {
      options[key] = Number(value);
    } else {
      options[key] = value;
    }
  }

  return options;
}

function printHelp() {
  console.log(`Screenshot harness for Torment.

Usage: bun scripts/shot.js [scenario] [options]

Scenarios
  menu          title screen (default)
  village       the village over a full campaign
  shop          the market panel open in the village
  hall          the hall panel open in the village
  save          the save panel open in the village
  battle        start the gate battle and wait for the player's turn
  result        force a victory screen
  models        contact sheet of every GLB under assets/

Options
  -o, --out <path>     output PNG (default: shots/<scenario>.png)
  -u, --url <path>     load an arbitrary page instead of a scenario
  -e, --eval <js>      run JS in the page before capturing
  -w, --width <px>     viewport width (default 1440)
  -h, --height <px>    viewport height (default 900)
      --scale <n>      device pixel ratio (default 1)
      --seed <n>       game seed appended to the URL (default 1234)
      --wait <ms>      settle time before capture (default 900)
      --frames <n>     capture n frames
      --every <ms>     delay between frames (default 600)
      --headed         use a real window (GPU rendering)
      --full           capture the full scrollable page
      --no-server      reuse an already running server
      --port <n>       dev server port (default 9999)
      --strict         fail on console errors as well as page errors
      --quiet          only print on failure
  -n                   alias for --frames
`);
}
