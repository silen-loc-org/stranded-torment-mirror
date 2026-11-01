// Application shell: title and village menus, session flow, DOM overlay UI, and
// input wiring.

import { CARDS, CHARACTERS, HEROINE_IDS, RECRUIT_HONOR, STARTING_CARDS, cardPrice } from './catalog.js';
import { sameHex } from './hex.js';
import { GOLD_PER_VICTORY, marketCards } from './profile.js';
import { SAVE_SLOTS, readSlot, writeSlot } from './saves.js';
import { Session } from './session.js';
import { BattleView } from './view.js';

const canvas = document.querySelector('#scene');
const ui = {
  topbar: document.querySelector('#topbar'),
  encounterName: document.querySelector('#encounter-name'),
  roundChip: document.querySelector('#round-chip'),
  saveBattle: document.querySelector('#save-battle'),
  leaveBattle: document.querySelector('#leave-battle'),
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
  title: document.querySelector('#title'),
  menu: document.querySelector('#menu'),
  result: document.querySelector('#result'),
  dialog: document.querySelector('#dialog'),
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
  // The heroine picked on the new-game screen, and whether that screen is open.
  choosing: false,
  starter: 'aislinn',
  // An open village or save panel: 'shop', 'hall', 'save' or 'load'.
  dialog: null,
};

const OUTCOME_TEXT = {
  victory: 'The Torment breaks before you. The gate holds.',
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
  open: (kind) => openDialog(kind),
  refresh: () => updateUi(true),
  cards: CARDS.map((card) => ({ id: card.id, heroine: card.heroine })),
};

const escapeHtml = (value) =>
  String(value).replace(
    /[&<>"']/g,
    (character) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character],
  );

const cardName = (id) => CARDS.find((card) => card.id === id)?.name ?? id;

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
  const screen = snapshot.screen;
  const inBattle = Boolean(snapshot.battle);
  ui.topbar.classList.toggle('hidden', !inBattle);
  ui.chronicle.classList.toggle('hidden', !inBattle);
  ui.handPanel.classList.toggle('hidden', !inBattle || screen === 'result');
  ui.saveBattle.classList.toggle('hidden', screen !== 'battle');
  ui.leaveBattle.classList.toggle('hidden', screen !== 'battle');
  ui.title.classList.toggle('hidden', screen !== 'title');
  ui.menu.classList.toggle('hidden', screen !== 'village');
  ui.result.classList.toggle('hidden', screen !== 'result');

  if (screen === 'title') renderTitle();
  if (screen === 'village') renderVillage(snapshot);
  if (inBattle) renderHud(snapshot);
  if (screen === 'result') renderResult(snapshot);
  renderDialog(snapshot);
}

/** Heroine rules text, shared by the title screen and the village notice. */
function rulesHtml() {
  return `
    <ul>
      <li><b>Initiative.</b> Units act once per round, fastest first. The turn order is shown at the top.</li>
      <li><b>Move.</b> Green hexes are reachable with the active heroine's remaining movement. Click one to move; movement does not end the turn.</li>
      <li><b>Act.</b> Red hexes hold enemies in attack range. Click one for a basic attack, or click a card to play an ability. Attacking or playing a card ends the turn.</li>
      <li><b>Cards.</b> Each heroine fights with the cards she owns. She starts a battle with three in hand and draws one at the start of each of her turns. Cards cost fervor: +2 at the start of her turn, maximum 6.</li>
      <li><b>Cards with a target.</b> Click the card, then click a highlighted hex. Press <b>Esc</b> or right-click to cancel. Self-only cards play immediately.</li>
      <li><b>Retaliation.</b> A surviving defender strikes back once per round for half its damage.</li>
      <li><b>Winning.</b> Break every Torment unit. If every heroine falls, the battle is lost. After 20 rounds the battle is a draw.</li>
      <li><b>Honor and gold.</b> Every Torment unit you break pays honor and gold, even in defeat. A victory adds gold. Honor recruits heroines in the hall; gold buys cards in the market.</li>
      <li><b>Keys.</b> <b>1–6</b> pick a card, <b>Space</b> ends the turn, <b>Esc</b> cancels aiming.</li>
    </ul>`;
}

function heroineRow(id) {
  const character = CHARACTERS[id];
  return `<span class="party-chip">
    <span class="chip-portrait"><img src="${character.portrait}" alt="" /></span>
    <span class="chip-name">${escapeHtml(character.name)}</span>
  </span>`;
}

function renderTitle() {
  if (state.choosing) {
    ui.title.innerHTML = chooseHtml();
    ui.title.querySelectorAll('[data-starter]').forEach((button) => {
      button.addEventListener('click', () => {
        state.starter = button.dataset.starter;
        updateUi(true);
      });
    });
    ui.title.querySelector('[data-action="back"]').addEventListener('click', () => {
      state.choosing = false;
      updateUi(true);
    });
    ui.title.querySelector('[data-action="begin"]').addEventListener('click', () => {
      state.choosing = false;
      transition({ type: 'newGame', starter: state.starter });
    });
    return;
  }

  ui.title.innerHTML = `
    <section class="title-page">
      <p class="eyebrow">Bala's Rest · the last wall on the lake road</p>
      <h1>Torment</h1>
      <p class="village-lede">
        The wall is the border. Beyond it, the mist is gathering; below it, the village
        keeps its lamps lit. Hold the gate.
      </p>
      <nav class="title-menu" aria-label="Main menu">
        <button class="btn primary" type="button" data-action="new">New game</button>
        <button class="btn" type="button" data-action="load">Load game</button>
        <button class="btn ghost" type="button" data-action="rules" aria-expanded="false" aria-controls="title-rules">How to fight</button>
      </nav>
      <div class="title-rules notice-panel" id="title-rules" hidden>${rulesHtml()}</div>
    </section>`;

  ui.title.querySelector('[data-action="new"]').addEventListener('click', () => {
    state.choosing = true;
    updateUi(true);
  });
  ui.title.querySelector('[data-action="load"]').addEventListener('click', () => openDialog('load'));
  bindRulesToggle(ui.title);
}

function chooseHtml() {
  const cards = HEROINE_IDS.map((id) => {
    const character = CHARACTERS[id];
    const chosen = id === state.starter;
    return `
      <button class="choose-card" type="button" data-starter="${id}" aria-pressed="${chosen}">
        <span class="choose-portrait"><img src="${character.portrait}" alt="" /></span>
        <span class="choose-ident">
          <strong>${escapeHtml(character.name)}</strong>
          <span>${escapeHtml(character.title)}</span>
        </span>
        <p>${escapeHtml(character.blurb)}</p>
        <span class="choose-stats">${character.health} HP · ${character.damage} DMG · ${character.movement} MOVE · ${character.range} RANGE</span>
        <span class="choose-cards">Starts with ${STARTING_CARDS[id].map((cardId) => escapeHtml(cardName(cardId))).join(', ')}</span>
      </button>`;
  }).join('');

  return `
    <section class="title-page choose-page">
      <p class="eyebrow">New game</p>
      <h1 class="choose-title">Choose who holds the gate first</h1>
      <p class="village-lede">
        The other two can join you later in the village hall, for honor earned by breaking the Torment.
      </p>
      <div class="choose-row">${cards}</div>
      <div class="title-menu">
        <button class="btn ghost" type="button" data-action="back">Back <kbd>Esc</kbd></button>
        <button class="btn primary" type="button" data-action="begin">Begin</button>
      </div>
    </section>`;
}

function renderVillage(snapshot) {
  const profile = snapshot.profile;
  const level = snapshot.encounters[0];
  const forSale = marketCards(profile).length;
  const waiting = HEROINE_IDS.filter((id) => !profile.party.includes(id)).length;

  ui.menu.innerHTML = `
    <header class="village-title">
      <p class="eyebrow">Bala's Rest · the last wall on the lake road</p>
      <h1>Torment</h1>
      <p class="village-lede">
        The Torment massing at the gate is the only road left. Spend what you have won, then hold it.
      </p>
    </header>

    <div class="village-bar" role="toolbar" aria-label="Campaign">
      <span class="currency honor" title="Earned for every Torment unit broken"><b>${profile.honor}</b> honor</span>
      <span class="currency gold" title="Earned from kills and victories"><b>${profile.gold}</b> gold</span>
      <button class="btn ghost" type="button" data-action="save">Save</button>
      <button class="btn ghost" type="button" data-action="load">Load</button>
      <button class="btn ghost" type="button" data-action="title">Main menu</button>
    </div>

    <nav class="wall-markers" aria-label="Places in the village">
      <button class="wall-marker" type="button" data-marker="gate" data-action="battle"
        aria-label="${escapeHtml(`${level.approach}. ${level.name}. ${level.subtitle}`)}">
        <span class="marker-plaque">
          <span class="marker-head">
            <span class="marker-roman">I</span>
            <span class="marker-approach">${escapeHtml(level.approach)}</span>
          </span>
          <span class="marker-detail">
            <strong>${escapeHtml(level.name)}</strong>
            <small>${escapeHtml(level.subtitle)}</small>
            <span class="marker-foes">${level.enemies} foes at the wall</span>
          </span>
        </span>
      </button>
      <button class="wall-marker" type="button" data-marker="market" data-action="shop"
        aria-label="The market. Cards for gold.">
        <span class="marker-plaque">
          <span class="marker-head"><span class="marker-approach">Market</span></span>
          <span class="marker-detail">
            <strong>The market</strong>
            <small>Cards for your heroines, paid in gold.</small>
            <span class="marker-foes">${forSale} cards for sale</span>
          </span>
        </span>
      </button>
      <button class="wall-marker" type="button" data-marker="hall" data-action="hall"
        aria-label="The hall. Recruit heroines for honor.">
        <span class="marker-plaque">
          <span class="marker-head"><span class="marker-approach">Hall</span></span>
          <span class="marker-detail">
            <strong>The hall</strong>
            <small>Recruit heroines who are not yet with you, paid in honor.</small>
            <span class="marker-foes">${waiting} waiting to join</span>
          </span>
        </span>
      </button>
    </nav>

    <section class="village-party" aria-label="Your party">
      <p class="eyebrow">Your party</p>
      <div class="party-row">${profile.party.map(heroineRow).join('')}</div>
    </section>

    <aside class="village-notice">
      <button class="notice-toggle" id="rules-toggle" type="button" aria-expanded="false" aria-controls="rules-panel">
        <span class="notice-mark" aria-hidden="true">✦</span>
        How to fight
      </button>
      <div class="notice-panel" id="rules-panel" hidden>${rulesHtml()}</div>
    </aside>`;

  ui.menu.querySelectorAll('[data-action]').forEach((button) => {
    button.addEventListener('click', () => villageAction(button.dataset.action));
  });
  bindRulesToggle(ui.menu);
  positionMenuMarkers();
}

function villageAction(action) {
  switch (action) {
    case 'battle':
      startEncounter(0);
      break;
    case 'shop':
      openDialog('shop');
      break;
    case 'hall':
      openDialog('hall');
      break;
    case 'save':
      openDialog('save');
      break;
    case 'load':
      openDialog('load');
      break;
    case 'title':
      transition({ type: 'title' });
      break;
    default:
      break;
  }
}

function bindRulesToggle(root) {
  const toggle = root.querySelector('[aria-controls="rules-panel"], [aria-controls="title-rules"]');
  const panel = toggle ? root.querySelector(`#${toggle.getAttribute('aria-controls')}`) : null;
  toggle?.addEventListener('click', () => {
    const open = toggle.getAttribute('aria-expanded') === 'true';
    toggle.setAttribute('aria-expanded', String(!open));
    panel.hidden = open;
  });
}

/** Keep the village markers pinned to their anchors on the wall, street and hall. */
function positionMenuMarkers() {
  if (!ui.menu || ui.menu.classList.contains('hidden')) return;
  const compact = window.innerWidth < 880;
  const anchors = compact ? {} : view.menuAnchors();
  for (const button of ui.menu.querySelectorAll('[data-marker]')) {
    const anchor = anchors[button.dataset.marker];
    if (!anchor?.visible) {
      button.style.left = '';
      button.style.top = '';
      continue;
    }
    button.style.left = `${anchor.x}px`;
    button.style.top = `${anchor.y}px`;
  }
}

// ---------------------------------------------------------------- dialogs

function openDialog(kind) {
  state.dialog = kind;
  updateUi(true);
}

function closeDialog() {
  state.dialog = null;
  updateUi(true);
}

function renderDialog(snapshot) {
  const kind = state.dialog;
  ui.dialog.classList.toggle('hidden', !kind);
  if (!kind) {
    ui.dialog.innerHTML = '';
    return;
  }
  const bodies = {
    shop: () => shopHtml(snapshot.profile),
    hall: () => hallHtml(snapshot.profile),
    save: () => slotsHtml('save', snapshot),
    load: () => slotsHtml('load', snapshot),
  };
  ui.dialog.innerHTML = `
    <section class="dialog-card" role="dialog" aria-modal="true" aria-labelledby="dialog-title">
      <div class="dialog-body">${bodies[kind]()}</div>
      <footer class="dialog-foot">
        <button class="btn ghost" type="button" data-close>Close <kbd>Esc</kbd></button>
      </footer>
    </section>`;

  ui.dialog.querySelector('[data-close]').addEventListener('click', closeDialog);
  ui.dialog.querySelectorAll('[data-buy]').forEach((button) => {
    button.addEventListener('click', () => {
      const card = button.dataset.buy;
      if (runCommand({ type: 'buy', card })) showToast(`${cardName(card)} is yours.`);
      updateUi(true);
    });
  });
  ui.dialog.querySelectorAll('[data-recruit]').forEach((button) => {
    button.addEventListener('click', () => {
      const heroine = button.dataset.recruit;
      if (runCommand({ type: 'recruit', heroine })) {
        showToast(`${CHARACTERS[heroine].name} joins the party.`);
      }
      updateUi(true);
    });
  });
  ui.dialog.querySelectorAll('[data-save]').forEach((button) => {
    button.addEventListener('click', () => saveToSlot(Number(button.dataset.save)));
  });
  ui.dialog.querySelectorAll('[data-load]').forEach((button) => {
    button.addEventListener('click', () => loadFromSlot(Number(button.dataset.load)));
  });
}

function shopHtml(profile) {
  const groups = profile.party
    .map((id) => {
      const character = CHARACTERS[id];
      const rows = CARDS.filter((card) => card.heroine === id)
        .map((card) => {
          const owned = profile.cards[id].includes(card.id);
          const price = cardPrice(card);
          const affordable = profile.gold >= price;
          const action = owned
            ? '<span class="shop-owned">Owned</span>'
            : `<button class="btn ${affordable ? 'primary' : ''}" type="button" data-buy="${card.id}" ${affordable ? '' : 'disabled'}>${price} gold</button>`;
          return `
            <li class="shop-row ${owned ? 'owned' : ''}">
              <span class="shop-art"><img src="${card.icon}" alt="" /></span>
              <span class="shop-text">
                <strong>${escapeHtml(card.name)} <em>${card.cost} fervor</em></strong>
                <small>${escapeHtml(card.text)}</small>
              </span>
              ${action}
            </li>`;
        })
        .join('');
      return `<h3>${escapeHtml(character.name)} <span>${escapeHtml(character.title)}</span></h3>
        <ul class="shop-list">${rows}</ul>`;
    })
    .join('');

  return `
    <header class="dialog-head">
      <p class="eyebrow">The market</p>
      <h2 id="dialog-title">Cards for sale</h2>
      <p class="dialog-sub">You have <b>${profile.gold}</b> gold. Cards cost 30 gold per point of fervor.</p>
    </header>
    ${groups}`;
}

function hallHtml(profile) {
  const rows = HEROINE_IDS.map((id) => {
    const character = CHARACTERS[id];
    const joined = profile.party.includes(id);
    const cost = RECRUIT_HONOR[id];
    const affordable = profile.honor >= cost;
    const action = joined
      ? '<span class="shop-owned">With you</span>'
      : `<button class="btn ${affordable ? 'primary' : ''}" type="button" data-recruit="${id}" ${affordable ? '' : 'disabled'}>Recruit · ${cost} honor</button>`;
    return `
      <li class="recruit-row ${joined ? 'joined' : ''}">
        <span class="recruit-portrait"><img src="${character.portrait}" alt="" /></span>
        <span class="recruit-text">
          <strong>${escapeHtml(character.name)} <span>${escapeHtml(character.title)}</span></strong>
          <small>${escapeHtml(character.blurb)}</small>
        </span>
        ${action}
      </li>`;
  }).join('');

  return `
    <header class="dialog-head">
      <p class="eyebrow">The hall</p>
      <h2 id="dialog-title">Heroines who will join you</h2>
      <p class="dialog-sub">You have <b>${profile.honor}</b> honor. Honor is earned for every Torment unit you break.</p>
    </header>
    <ul class="recruit-list">${rows}</ul>`;
}

function slotsHtml(kind, snapshot) {
  const saving = kind === 'save';
  const rows = Array.from({ length: SAVE_SLOTS }, (_, index) => {
    const record = readSlot(index);
    let info = '<em>Empty</em>';
    let detail = '';
    if (record) {
      const label = record.label;
      info = `${escapeHtml(label.where)} · ${escapeHtml(label.party)} · ${label.honor} honor · ${label.gold} gold`;
      detail = `<small>${escapeHtml(new Date(record.savedAt).toLocaleString())}</small>`;
    }
    const action = saving
      ? `<button class="btn ${record ? '' : 'primary'}" type="button" data-save="${index}">${record ? 'Overwrite' : 'Save here'}</button>`
      : `<button class="btn primary" type="button" data-load="${index}" ${record ? '' : 'disabled'}>Load</button>`;
    return `
      <li class="slot-row">
        <span class="slot-num">Slot ${index + 1}</span>
        <span class="slot-info">${info}${detail}</span>
        ${action}
      </li>`;
  }).join('');

  const note = saving && snapshot.screen === 'battle'
    ? '<p class="dialog-sub">Saving mid-battle keeps the fight exactly as it stands.</p>'
    : '';
  return `
    <header class="dialog-head">
      <p class="eyebrow">${saving ? 'Save the game' : 'Load a game'}</p>
      <h2 id="dialog-title">${saving ? 'Choose a slot' : 'Choose a save'}</h2>
      ${note}
    </header>
    <ul class="slot-list">${rows}</ul>`;
}

function saveToSlot(index) {
  try {
    writeSlot(index, session.serialize(), session.saveLabel());
    showToast(`Saved to slot ${index + 1}.`);
  } catch (error) {
    showToast(error.message);
  }
  updateUi(true);
}

function loadFromSlot(index) {
  const record = readSlot(index);
  if (!record) {
    showToast('That slot is empty.');
    return;
  }
  try {
    session.load(record.state);
  } catch (error) {
    showToast(error.message);
    return;
  }
  state.selectedCard = null;
  state.hover = null;
  state.enemyWait = 0.7;
  state.dialog = null;
  state.choosing = false;
  if (session.battle) view.resetBattle(session.serial);
  drainEvents();
  updateUi(true);
  showToast('Game loaded.');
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
  const rewards = snapshot.rewards ?? { honor: 0, gold: 0, kills: 0 };
  const survivors = battle
    ? battle.units.filter((unit) => unit.team === 'allies' && unit.health > 0).length
    : 0;
  const village = `<button class="btn ${won ? 'primary' : 'ghost'}" type="button" data-action="village">Return to village</button>`;
  const retry = `<button class="btn ${won ? 'ghost' : 'primary'}" type="button" data-action="retry">Fight again</button>`;

  ui.result.innerHTML = `
    <div class="result-card ${outcome}">
      <p class="eyebrow">${battle ? escapeHtml(battle.name) : ''}</p>
      <h2>${won ? 'Victory' : outcome === 'defeat' ? 'Defeat' : 'Draw'}</h2>
      <p>${OUTCOME_TEXT[outcome] ?? ''}</p>
      <div class="tally">
        <div><b>${battle?.round ?? '—'}</b><span>Rounds</span></div>
        <div><b>${rewards.kills}</b><span>Torment broken</span></div>
        <div><b>${survivors}</b><span>Heroines standing</span></div>
      </div>
      <div class="rewards">
        <span class="reward honor"><b>+${rewards.honor}</b> honor</span>
        <span class="reward gold"><b>+${rewards.gold}</b> gold${won ? `<small>includes ${GOLD_PER_VICTORY} for the victory</small>` : ''}</span>
      </div>
      <div class="result-actions">${won ? village + retry : retry + village}</div>
    </div>`;

  ui.result.querySelectorAll('[data-action]').forEach((button) => {
    button.addEventListener('click', () => {
      if (button.dataset.action === 'retry') transition({ type: 'retry' });
      else transition({ type: 'village' });
    });
  });
}

// ------------------------------------------------------------------ commands

function updateUi(force = false) {
  const snapshot = session.snapshot();
  const key = [
    snapshot.screen,
    snapshot.revision,
    snapshot.serial,
    snapshot.battle?.version ?? 0,
    state.selectedCard,
    state.dialog,
    state.choosing,
    state.starter,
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

/** Apply a session command, reporting failures as a toast. */
function runCommand(command) {
  try {
    session.receive(command);
    return true;
  } catch (error) {
    showToast(error.message);
    return false;
  }
}

function startEncounter(index) {
  transition({ type: 'start', index });
}

function transition(command) {
  if (!runCommand(command)) return;
  state.selectedCard = null;
  state.hover = null;
  state.enemyWait = 0.7;
  state.dialog = null;
  if (command.type === 'newGame' || command.type === 'title') state.choosing = false;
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
ui.saveBattle.addEventListener('click', () => openDialog('save'));
ui.leaveBattle.addEventListener('click', () => {
  const leave = window.confirm(
    'Leave this battle for the main menu? Its progress is lost, and it pays no honor or gold.',
  );
  if (leave) transition({ type: 'title' });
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

/** Collapse an open "How to fight" panel, if one is showing. */
function closeRules() {
  const toggle = document.querySelector('.notice-toggle[aria-expanded="true"], .btn[aria-expanded="true"]');
  const panel = toggle ? document.getElementById(toggle.getAttribute('aria-controls')) : null;
  if (!toggle || !panel) return;
  toggle.setAttribute('aria-expanded', 'false');
  panel.hidden = true;
}

window.addEventListener('keydown', (event) => {
  if (state.dialog) {
    if (event.code === 'Escape') {
      event.preventDefault();
      closeDialog();
    }
    return;
  }
  const snapshot = session.snapshot();
  if (snapshot.screen === 'title') {
    if (event.code === 'Escape') {
      if (state.choosing) {
        state.choosing = false;
        updateUi(true);
      } else {
        closeRules();
      }
    }
    return;
  }
  if (snapshot.screen === 'village') {
    if (event.code === 'Escape') closeRules();
    return;
  }
  if (snapshot.screen === 'result') {
    if (event.code === 'Space' || event.code === 'Enter') {
      event.preventDefault();
      transition({ type: snapshot.outcome === 'victory' ? 'village' : 'retry' });
    } else if (event.code === 'KeyR') {
      transition({ type: 'retry' });
    } else if (event.code === 'Escape') {
      transition({ type: 'village' });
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
  if (snapshot.screen === 'village') positionMenuMarkers();
  view.render();
  updateUi();
  requestAnimationFrame(frame);
}
frame.last = performance.now();

boot();
