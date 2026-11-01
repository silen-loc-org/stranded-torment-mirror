// Application shell: session flow, DOM overlay UI, and input wiring.

import { CHARACTERS, HEROINE_IDS } from './catalog.js';
import { sameHex } from './hex.js';
import { Session } from './session.js';
import { BattleView } from './view.js';

const canvas = document.querySelector('#scene');
const ui = {
  topbar: document.querySelector('#topbar'),
  encounterName: document.querySelector('#encounter-name'),
  roundChip: document.querySelector('#round-chip'),
  turnOrder: document.querySelector('#turn-order'),
  chronicle: document.querySelector('#chronicle'),
  log: document.querySelector('#log'),
  handPanel: document.querySelector('#hand-panel'),
  heroStrip: document.querySelector('#hero-strip'),
  hand: document.querySelector('#hand'),
  endTurn: document.querySelector('#end-turn'),
  cancelTarget: document.querySelector('#cancel-target'),
  toast: document.querySelector('#toast'),
  unitTip: document.querySelector('#unit-tip'),
  menu: document.querySelector('#menu'),
  result: document.querySelector('#result'),
};

// A `?seed=` query parameter makes a battle reproducible for screenshots and
// bug reports; without it every load gets a fresh shuffle.
const requestedSeed = Number(new URLSearchParams(window.location.search).get('seed'));
const initialSeed =
  Number.isInteger(requestedSeed) && requestedSeed > 0
    ? requestedSeed >>> 0
    : (Date.now() ^ Math.floor(Math.random() * 0xffffffff)) >>> 0;
const session = new Session(initialSeed);
const view = new BattleView(canvas);

const state = {
  selectedCard: null,
  hover: null,
  pointer: { x: 0, y: 0 },
  enemyWait: 0,
  key: null,
  toastTimer: null,
};

const ROMAN = ['I', 'II', 'III'];
const OUTCOME_TEXT = {
  victory: 'The Torment breaks before you. The road ahead is yours.',
  defeat: 'The mist closes over the fallen. The Torment endures — for now.',
  draw: 'Neither side yields. The Torment withdraws into the dark.',
};

// Debug handle for the browser console and automated smoke checks
// (`scripts/shot.js` drives the game through it).
window.torment = {
  session,
  view,
  state,
  ready: false,
  start: (index) => startEncounter(index),
  transition: (command) => transition(command),
  command: (command) => battleCommand(command),
  refresh: () => updateUi(true),
};

const escapeHtml = (value) =>
  String(value).replace(
    /[&<>"']/g,
    (character) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character],
  );

/**
 * Turn a unit's 0xRRGGBB colour into the CSS custom properties the hand uses,
 * so the cards always take on the palette of whoever is acting.
 */
function heroinePalette(color) {
  const red = ((color >> 16) & 0xff) / 255;
  const green = ((color >> 8) & 0xff) / 255;
  const blue = (color & 0xff) / 255;
  const max = Math.max(red, green, blue);
  const min = Math.min(red, green, blue);
  const delta = max - min;
  const lightness = (max + min) / 2;
  const saturation = delta === 0 ? 0 : delta / (1 - Math.abs(2 * lightness - 1));
  let hue = 0;
  if (delta !== 0) {
    if (max === red) hue = ((green - blue) / delta) % 6;
    else if (max === green) hue = (blue - red) / delta + 2;
    else hue = (red - green) / delta + 4;
    hue = (hue * 60 + 360) % 360;
  }
  return [
    `--hero-h: ${hue.toFixed(1)}`,
    `--hero-s: ${(saturation * 100).toFixed(1)}%`,
    `--hero-l: ${(lightness * 100).toFixed(1)}%`,
    // The icons are sepia-toned to a gold (~40deg) before this rotation.
    `--hero-icon: ${(hue - 40).toFixed(1)}deg`,
  ].join('; ');
}

async function boot() {
  updateUi(true);
  await view.load();
  updateUi(true);
  window.torment.ready = true;
  requestAnimationFrame(frame);
}

// ---------------------------------------------------------------- UI drawing

function render(snapshot) {
  const hasBattle = Boolean(snapshot.battle);
  ui.topbar.classList.toggle('hidden', !hasBattle);
  ui.chronicle.classList.toggle('hidden', !hasBattle);
  ui.handPanel.classList.toggle('hidden', !hasBattle || snapshot.screen === 'result');
  ui.menu.classList.toggle('hidden', snapshot.screen !== 'menu');
  ui.result.classList.toggle('hidden', snapshot.screen !== 'result');

  if (snapshot.screen === 'menu') {
    renderMenu(snapshot);
  }
  if (hasBattle) {
    renderHud(snapshot);
  }
  if (snapshot.screen === 'result') {
    renderResult(snapshot);
  }
}

function renderMenu(snapshot) {
  const heroines = HEROINE_IDS.map((id, position) => {
    const character = CHARACTERS[id];
    return `
      <button class="heroine-chip" type="button" data-heroine="${id}"
        aria-pressed="${position === 0}" title="${escapeHtml(`${character.name} · ${character.title}`)}">
        <span class="chip-portrait"><img src="${character.portrait}" alt="" /></span>
        <span class="chip-name">${escapeHtml(character.name)}</span>
      </button>`;
  }).join('');

  const markers = snapshot.encounters
    .map((encounter) => {
      const locked = encounter.index >= snapshot.unlocked;
      const approach = encounter.approach ?? ROMAN[encounter.index];
      const detail = locked
        ? 'Sealed until the previous battle is won.'
        : encounter.subtitle;
      return `
        <button class="wall-marker" type="button" data-encounter="${encounter.index}"
          data-marker="${encounter.index}"
          aria-label="${escapeHtml(`${approach}. ${encounter.name}. ${detail}`)}"
          ${locked ? 'disabled' : ''}>
          <span class="marker-plaque">
            <span class="marker-head">
              <span class="marker-roman">${ROMAN[encounter.index]}</span>
              <span class="marker-approach">${escapeHtml(approach)}</span>
              ${locked ? '<span class="marker-lock">Sealed</span>' : ''}
            </span>
            <span class="marker-detail">
              <strong>${escapeHtml(encounter.name)}</strong>
              <small>${escapeHtml(detail)}</small>
              <span class="marker-foes">${encounter.enemies} foes at the wall</span>
            </span>
          </span>
        </button>`;
    })
    .join('');

  const first = CHARACTERS[HEROINE_IDS[0]];

  ui.menu.innerHTML = `
    <header class="village-title">
      <p class="eyebrow">Bala's Rest · the last wall on the lake road</p>
      <h1>Torment</h1>
      <p class="village-lede">
        The wall is the border. Beyond it, the mist is gathering; below it, the village
        keeps its lamps lit. Choose where the Torment breaks through.
      </p>
    </header>

    <nav class="wall-markers" aria-label="Where the Torment comes at the wall">${markers}</nav>

    <section class="village-heroines" aria-label="The three who hold the wall">
      <div class="heroine-picker" role="group" aria-label="Choose a heroine to inspect">${heroines}</div>
      <article class="heroine-readout" id="heroine-readout" aria-live="polite">
        ${heroineReadout(first)}
      </article>
    </section>

    <aside class="village-notice">
      <button class="notice-toggle" id="rules-toggle" type="button" aria-expanded="false" aria-controls="rules-panel">
        <span class="notice-mark" aria-hidden="true">✦</span>
        How to fight
      </button>
      <div class="notice-panel" id="rules-panel" hidden>
        <ul>
          <li><b>Initiative.</b> Units act once per round, fastest first. The turn order is shown at the top.</li>
          <li><b>Move.</b> Green hexes are reachable with the active heroine's remaining movement. Click one to move; movement does not end the turn.</li>
          <li><b>Act.</b> Red hexes hold enemies in attack range. Click one for a basic attack, or click a card to play an ability. Attacking or playing a card ends the turn.</li>
          <li><b>Cards.</b> Each heroine owns five ability cards. You start with three in hand and draw one at the start of each of her turns. Cards cost fervor: +2 at the start of her turn, maximum 6.</li>
          <li><b>Cards with a target.</b> Click the card, then click a highlighted hex. Press <b>Esc</b> or right-click to cancel. Self-only cards play immediately.</li>
          <li><b>Retaliation.</b> A surviving defender strikes back once per round for half its damage.</li>
          <li><b>Winning.</b> Break every Torment unit. If every heroine falls, the encounter is lost. After 20 rounds the battle is a draw.</li>
          <li><b>Keys.</b> <b>1–6</b> pick a card, <b>Space</b> ends the turn, <b>Esc</b> cancels aiming.</li>
        </ul>
      </div>
    </aside>`;

  ui.menu.querySelectorAll('[data-encounter]').forEach((button) => {
    button.addEventListener('click', () => startEncounter(Number(button.dataset.encounter)));
  });

  const readout = ui.menu.querySelector('#heroine-readout');
  const chips = [...ui.menu.querySelectorAll('[data-heroine]')];
  const selectHeroine = (id) => {
    const character = CHARACTERS[id];
    if (!character) return;
    readout.innerHTML = heroineReadout(character);
    chips.forEach((chip) => {
      chip.setAttribute('aria-pressed', String(chip.dataset.heroine === id));
    });
  };
  chips.forEach((chip) => {
    chip.addEventListener('pointerenter', () => selectHeroine(chip.dataset.heroine));
    chip.addEventListener('focus', () => selectHeroine(chip.dataset.heroine));
    chip.addEventListener('click', () => selectHeroine(chip.dataset.heroine));
  });

  const toggle = ui.menu.querySelector('#rules-toggle');
  const panel = ui.menu.querySelector('#rules-panel');
  toggle?.addEventListener('click', () => {
    const open = toggle.getAttribute('aria-expanded') === 'true';
    toggle.setAttribute('aria-expanded', String(!open));
    panel.hidden = open;
  });

  positionMenuMarkers();
}

function heroineReadout(character) {
  return `
    <div class="readout-head">
      <span class="readout-portrait"><img src="${character.portrait}" alt="" /></span>
      <span class="readout-ident">
        <strong>${escapeHtml(character.name)}</strong>
        <span>${escapeHtml(character.title)}</span>
      </span>
    </div>
    <p>${escapeHtml(character.blurb)}</p>
    <div class="readout-stats">
      <span>${character.health} HP</span>
      <span>${character.damage} DMG</span>
      <span>${character.movement} MOVE</span>
      <span>${character.range} RANGE</span>
      <span>INIT ${character.initiative}</span>
    </div>`;
}

/** Keep the encounter plaques pinned to their points on the village wall. */
function positionMenuMarkers() {
  if (!ui.menu || ui.menu.classList.contains('hidden')) return;
  const buttons = [...ui.menu.querySelectorAll('[data-marker]')];
  if (buttons.length === 0) return;
  const compact = window.innerWidth < 880;
  const anchors = compact ? [] : view.menuAnchors();
  buttons.forEach((button, index) => {
    const anchor = anchors[index];
    if (!anchor?.visible) {
      button.style.left = '';
      button.style.top = '';
      return;
    }
    button.style.left = `${anchor.x}px`;
    button.style.top = `${anchor.y}px`;
  });
}

function renderHud(snapshot) {
  const battle = snapshot.battle;
  ui.encounterName.textContent = battle.name;
  ui.roundChip.textContent = `Round ${battle.round}`;

  const nameCounts = new Map();
  for (const entry of battle.turnOrder) {
    nameCounts.set(entry.name, (nameCounts.get(entry.name) ?? 0) + 1);
  }
  const ordinals = new Map();
  ui.turnOrder.innerHTML = battle.turnOrder
    .map((entry) => {
      const ordinal = (ordinals.get(entry.name) ?? 0) + 1;
      ordinals.set(entry.name, ordinal);
      const label = nameCounts.get(entry.name) > 1 ? `${entry.name} ${ordinal}` : entry.name;
      const portrait = CHARACTERS[entry.character]?.portrait;
      const classes = [
        entry.team === 'torment' ? 'enemy' : 'ally',
        entry.id === battle.current ? 'current' : '',
        entry.health <= 0 ? 'dead' : '',
      ]
        .filter(Boolean)
        .join(' ');
      return `<li class="${classes}" title="${escapeHtml(label)}">
        <span class="turn-portrait">
          ${portrait ? `<img src="${portrait}" alt="" />` : ''}
          <span class="initiative">${entry.initiative}</span>
        </span>
        <span class="who">${escapeHtml(label)}</span>
      </li>`;
    })
    .join('');

  ui.log.innerHTML = battle.log
    .map(
      (line, index) =>
        `<li class="${index === battle.log.length - 1 ? 'latest' : ''}">${escapeHtml(line)}</li>`,
    )
    .join('');

  renderHeroStrip(battle);
  renderHand(battle);

  ui.endTurn.disabled = !battle.isPlayerTurn;
  ui.cancelTarget.classList.toggle('hidden', state.selectedCard === null);
  const hint = document.querySelector('#hint');
  if (hint) {
    hint.textContent = !battle.isPlayerTurn
      ? 'The Torment is acting…'
      : state.selectedCard !== null
        ? 'Click a highlighted hex to resolve the card · Esc cancels'
        : 'Green: move · Red: attack · Click a card to aim';
  }
}

function renderHeroStrip(battle) {
  const unit = battle.units.find((candidate) => candidate.id === battle.current);
  if (!unit) {
    ui.heroStrip.innerHTML = '';
    return;
  }

  if (unit.team !== 'allies') {
    ui.heroStrip.innerHTML = `
      <div class="enemy-turn">${escapeHtml(unit.name)} · ${escapeHtml(unit.title)} acts</div>`;
    return;
  }

  const character = CHARACTERS[unit.character];
  const statuses = [];
  if (unit.wardRounds > 0) statuses.push(`<span class="status ward">Ward ${unit.ward}</span>`);
  if (unit.poisonRounds > 0) statuses.push(`<span class="status poison">Poison ${unit.poison}</span>`);
  if (unit.markedRounds > 0) statuses.push(`<span class="status marked">Marked +${unit.marked}</span>`);
  if (unit.rooted > 0) statuses.push(`<span class="status rooted">Rooted</span>`);

  const pips = Array.from({ length: battle.maxFervor }, (_, index) => {
    return `<span class="pip ${index < unit.fervor ? 'filled' : ''}"></span>`;
  }).join('');

  ui.heroStrip.innerHTML = `
    <div class="hero-portrait"><img src="${character.portrait}" alt="" /></div>
    <div class="hero-details">
      <h2>${escapeHtml(unit.name)}<span>${escapeHtml(unit.title)}</span></h2>
      <div class="hero-stats">
        <span>HP <b>${unit.health}/${unit.maxHealth}</b></span>
        <span>Move <b>${unit.movementLeft}/${unit.movement}</b></span>
        <span>Range <b>${unit.range}</b></span>
        <span>Damage <b>${unit.damage}</b></span>
        <span>Armour <b>${unit.armor}</b></span>
      </div>
    </div>
    <div class="fervor"><span class="fervor-label">Fervor</span>${pips}</div>
    <div class="status-list">${statuses.join('')}</div>`;
}

function renderHand(battle) {
  if (!battle.isPlayerTurn) {
    ui.hand.innerHTML = '';
    return;
  }
  if (battle.hand.length === 0) {
    ui.hand.innerHTML = '<p class="lede">No cards in hand. End the turn to draw again.</p>';
    return;
  }
  const active = battle.units.find((unit) => unit.id === battle.current);
  const palette = heroinePalette(active?.color ?? 0xe0b15a);
  ui.hand.innerHTML = battle.hand
    .map((card) => {
      const selected = state.selectedCard === card.index ? 'selected' : '';
      return `
        <button class="card ${selected}" type="button" data-card="${card.index}"
          style="${palette}"
          title="${escapeHtml(card.text)}"
          ${card.playable ? '' : 'disabled'}>
          <span class="card-cost">${card.cost}</span>
          <span class="card-art"><img src="${card.icon}" alt="" /></span>
          <span class="card-name">${escapeHtml(card.name)}</span>
          <span class="card-text">${escapeHtml(card.text)}</span>
        </button>`;
    })
    .join('');

  ui.hand.querySelectorAll('[data-card]').forEach((button) => {
    button.addEventListener('click', () => chooseCard(Number(button.dataset.card)));
  });
}

function renderResult(snapshot) {
  const outcome = snapshot.outcome ?? 'draw';
  const battle = snapshot.battle;
  const won = outcome === 'victory';
  const nextAvailable = won && snapshot.encounterIndex + 1 < snapshot.unlocked;
  const defeated = battle
    ? battle.units.filter((unit) => unit.team === 'torment' && unit.health <= 0).length
    : 0;
  const survivors = battle
    ? battle.units.filter((unit) => unit.team === 'allies' && unit.health > 0).length
    : 0;

  ui.result.innerHTML = `
    <div class="result-card ${outcome}">
      <p class="eyebrow">${battle ? escapeHtml(battle.name) : ''}</p>
      <h2>${won ? 'Victory' : outcome === 'defeat' ? 'Defeat' : 'Draw'}</h2>
      <p>${OUTCOME_TEXT[outcome] ?? ''}</p>
      <div class="tally">
        <div><b>${battle?.round ?? '—'}</b><span>Rounds</span></div>
        <div><b>${defeated}</b><span>Torment broken</span></div>
        <div><b>${survivors}</b><span>Heroines standing</span></div>
      </div>
      <div class="result-actions">
        ${nextAvailable ? '<button class="btn primary" type="button" data-action="next">Next encounter</button>' : ''}
        <button class="btn ${!won ? 'primary' : ''}" type="button" data-action="retry">Fight again</button>
        <button class="btn ${won && !nextAvailable ? 'primary' : nextAvailable ? 'ghost' : ''}" type="button" data-action="menu">Return to camp</button>
      </div>
    </div>`;

  ui.result.querySelectorAll('[data-action]').forEach((button) => {
    button.addEventListener('click', () => {
      const action = button.dataset.action;
      if (action === 'next') transition({ type: 'continue' });
      else if (action === 'retry') transition({ type: 'retry' });
      else transition({ type: 'menu' });
    });
  });
}

// ------------------------------------------------------------------ commands

function updateUi(force = false) {
  const snapshot = session.snapshot();
  const key = [
    snapshot.screen,
    snapshot.serial,
    snapshot.battle?.version ?? 0,
    state.selectedCard,
    snapshot.unlocked,
    snapshot.outcome,
  ].join('|');
  if (!force && key === state.key) return;
  state.key = key;
  render(snapshot);
  updateCursor();
}

function drainEvents(events = session.drainEvents()) {
  for (const event of events) {
    view.handleEvent(event);
    if (event.type === 'damage') floatText(event.unit, `−${event.amount}`, 'damage');
    if (event.type === 'heal') floatText(event.unit, `+${event.amount}`, 'heal');
  }
}

function floatText(unitId, text, kind) {
  const unit = session.snapshot().battle?.units.find((candidate) => candidate.id === unitId);
  if (!unit) return;
  const point = view.project(unit.hex, 1.25);
  const element = document.createElement('div');
  element.className = `float ${kind}`;
  element.textContent = text;
  element.style.left = `${point.x}px`;
  element.style.top = `${point.y}px`;
  document.body.appendChild(element);
  window.setTimeout(() => element.remove(), 980);
}

function showToast(message) {
  ui.toast.textContent = message;
  ui.toast.classList.add('show');
  window.clearTimeout(state.toastTimer);
  state.toastTimer = window.setTimeout(() => ui.toast.classList.remove('show'), 2400);
}

function startEncounter(index) {
  try {
    session.receive({ type: 'start', index });
    beginBattle();
  } catch (error) {
    showToast(error.message);
  }
}

function beginBattle() {
  state.selectedCard = null;
  state.hover = null;
  state.enemyWait = 0.7;
  view.resetBattle(session.serial);
  drainEvents();
  updateUi(true);
}

function transition(command) {
  try {
    session.receive(command);
  } catch (error) {
    showToast(error.message);
    return;
  }
  state.selectedCard = null;
  state.hover = null;
  state.enemyWait = 0.7;
  if (session.battle) view.resetBattle(session.serial);
  drainEvents();
  updateUi(true);
}

function battleCommand(command) {
  let events;
  try {
    events = session.receive({ type: 'battle', command });
  } catch (error) {
    showToast(error.message);
    return;
  }
  state.selectedCard = null;
  drainEvents(events);
  if (session.needsEnemyTurn()) state.enemyWait = 0.7;
  updateUi(true);
}

function chooseCard(index) {
  const snapshot = session.snapshot();
  const battle = snapshot.battle;
  if (!battle || !battle.isPlayerTurn) return;
  const card = battle.hand.find((candidate) => candidate.index === index);
  if (!card) return;
  if (!card.playable) {
    showToast('No fervor or no legal target for that card.');
    return;
  }
  if (!card.needsTarget) {
    battleCommand({ type: 'playCard', handIndex: index, target: null });
    return;
  }
  state.selectedCard = state.selectedCard === index ? null : index;
  updateUi();
}

function endTurn() {
  const snapshot = session.snapshot();
  if (!snapshot.battle?.isPlayerTurn) return;
  battleCommand({ type: 'endTurn' });
}

function updateCursor() {
  const snapshot = session.snapshot();
  const battle = snapshot.battle;
  if (!battle?.isPlayerTurn || !state.hover) {
    canvas.style.cursor = 'default';
    updateUnitTip();
    return;
  }
  let actionable = false;
  if (state.selectedCard !== null) {
    actionable = battle.cardTargets(state.selectedCard).some((cell) => sameHex(cell, state.hover));
  } else {
    const unit = session.battle?.unitAt(state.hover);
    actionable =
      (unit && unit.team !== 'allies' && snapshot.battle.attackable.includes(unit.id)) ||
      snapshot.battle.reachable.some((cell) => sameHex(cell, state.hover));
  }
  canvas.style.cursor = actionable ? 'pointer' : 'default';
  updateUnitTip();
}

function updateUnitTip() {
  const snapshot = session.snapshot();
  const unit = state.hover ? session.battle?.unitAt(state.hover) : null;
  if (snapshot.screen !== 'battle' || !unit || unit.health <= 0) {
    ui.unitTip.classList.add('hidden');
    return;
  }

  const statuses = [];
  if (unit.wardRounds > 0) statuses.push(`<span class="status ward">Ward ${unit.ward}</span>`);
  if (unit.poisonRounds > 0) statuses.push(`<span class="status poison">Poison ${unit.poison}</span>`);
  if (unit.markedRounds > 0) statuses.push(`<span class="status marked">Marked +${unit.marked}</span>`);
  if (unit.rooted > 0) statuses.push(`<span class="status rooted">Rooted</span>`);

  const portrait = CHARACTERS[unit.character]?.portrait;
  const ratio = Math.max(0, Math.min(1, unit.health / unit.maxHealth)) * 100;
  ui.unitTip.className = `unit-tip ${unit.team === 'allies' ? 'ally' : 'enemy'}`;
  ui.unitTip.innerHTML = `
    <div class="tip-head">
      <span class="tip-portrait">${portrait ? `<img src="${portrait}" alt="" />` : ''}</span>
      <span class="tip-ident">
        <strong class="tip-name">${escapeHtml(unit.name)}</strong>
        <span class="tip-title">${escapeHtml(unit.title)}</span>
      </span>
    </div>
    <div class="tip-hp"><i style="width:${ratio}%"></i></div>
    <div class="tip-stats">
      <span>HP <b>${unit.health}/${unit.maxHealth}</b></span>
      <span>Range <b>${unit.range}</b></span>
      <span>Damage <b>${unit.damage}</b></span>
      <span>Armour <b>${unit.armor}</b></span>
    </div>
    ${statuses.length > 0 ? `<div class="tip-status">${statuses.join('')}</div>` : ''}`;

  ui.unitTip.classList.remove('hidden');
  const width = 238;
  const height = ui.unitTip.offsetHeight || 132;
  ui.unitTip.style.left = `${Math.max(14, Math.min(state.pointer.x + 20, window.innerWidth - width - 14))}px`;
  ui.unitTip.style.top = `${Math.max(14, Math.min(state.pointer.y + 20, window.innerHeight - height - 14))}px`;
}

// -------------------------------------------------------------------- input

ui.endTurn.addEventListener('click', endTurn);
ui.cancelTarget.addEventListener('click', () => {
  state.selectedCard = null;
  updateUi();
});

canvas.addEventListener('pointermove', (event) => {
  const snapshot = session.snapshot();
  state.pointer = { x: event.clientX, y: event.clientY };
  state.hover = snapshot.screen === 'battle' ? view.pickHex(event.clientX, event.clientY) : null;
  updateCursor();
});

canvas.addEventListener('pointerleave', () => {
  state.hover = null;
  updateCursor();
});

ui.handPanel.addEventListener('pointerenter', () => {
  state.hover = null;
  updateCursor();
});

canvas.addEventListener('click', (event) => {
  const snapshot = session.snapshot();
  const battle = session.battle;
  if (snapshot.screen !== 'battle' || !battle || !battle.isPlayerTurn()) return;

  const cell = view.pickHex(event.clientX, event.clientY);
  if (!cell) {
    state.selectedCard = null;
    updateUi();
    return;
  }

  if (state.selectedCard !== null) {
    const targets = battle.cardTargets(state.selectedCard);
    if (!targets.some((target) => sameHex(target, cell))) {
      state.selectedCard = null;
      updateUi();
      return;
    }
    battleCommand({ type: 'playCard', handIndex: state.selectedCard, target: cell });
    return;
  }

  const targetUnit = battle.unitAt(cell);
  if (
    targetUnit &&
    targetUnit.team !== 'allies' &&
    snapshot.battle.attackable.includes(targetUnit.id)
  ) {
    battleCommand({ type: 'attack', target: targetUnit.id });
    return;
  }

  if (snapshot.battle.reachable.some((reachable) => sameHex(reachable, cell))) {
    battleCommand({ type: 'move', to: cell });
    return;
  }

  state.selectedCard = null;
  updateUi();
});

canvas.addEventListener('contextmenu', (event) => {
  event.preventDefault();
  state.selectedCard = null;
  updateUi();
});

window.addEventListener('keydown', (event) => {
  const snapshot = session.snapshot();
  if (snapshot.screen === 'menu') {
    if (event.code === 'Escape') {
      const toggle = document.querySelector('#rules-toggle');
      const panel = document.querySelector('#rules-panel');
      if (toggle && panel && toggle.getAttribute('aria-expanded') === 'true') {
        toggle.setAttribute('aria-expanded', 'false');
        panel.hidden = true;
      }
    }
    return;
  }
  if (snapshot.screen === 'result') {
    if (event.code === 'Space' || event.code === 'Enter') {
      event.preventDefault();
      const won = snapshot.outcome === 'victory';
      const nextAvailable = won && snapshot.encounterIndex + 1 < snapshot.unlocked;
      if (nextAvailable) transition({ type: 'continue' });
      else if (won) transition({ type: 'menu' });
      else transition({ type: 'retry' });
    } else if (event.code === 'KeyR') {
      transition({ type: 'retry' });
    } else if (event.code === 'Escape') {
      transition({ type: 'menu' });
    }
    return;
  }
  if (snapshot.screen !== 'battle') return;
  if (event.code === 'Space') {
    event.preventDefault();
    endTurn();
    return;
  }
  if (event.code === 'Escape') {
    state.selectedCard = null;
    updateUi();
    return;
  }
  const digit = Number(event.key);
  if (Number.isInteger(digit) && digit >= 1 && digit <= 6) {
    chooseCard(digit - 1);
  }
});

// --------------------------------------------------------------------- loop

function frame(now) {
  const delta = Math.min(0.05, (now - frame.last) / 1000 || 0);
  frame.last = now;

  if (session.screen === 'battle' && session.needsEnemyTurn()) {
    state.enemyWait -= delta;
    if (state.enemyWait <= 0) {
      state.enemyWait = 0.7;
      drainEvents(session.enemyAct());
      updateUi(true);
    }
  }

  const snapshot = session.snapshot();
  const cardTargets =
    state.selectedCard !== null && session.battle
      ? session.battle.cardTargets(state.selectedCard)
      : [];

  view.setHover(state.hover);
  view.setTargets(cardTargets);
  view.update(delta, snapshot, { selectedCard: state.selectedCard, hover: state.hover });
  if (snapshot.screen === 'menu') positionMenuMarkers();
  view.render();
  updateUi();
  requestAnimationFrame(frame);
}
frame.last = performance.now();

boot();
