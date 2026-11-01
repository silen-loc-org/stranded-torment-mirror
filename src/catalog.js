// Static game content: heroines, enemies, ability cards, and encounters.
// Everything here is plain data so the rules engine stays renderer agnostic.

export const ENEMY_TEAM = 'torment';

export const CHARACTERS = {
  aislinn: {
    id: 'aislinn',
    name: 'Aislinn',
    title: 'Dreamweaver',
    team: 'allies',
    health: 150,
    damage: 14,
    armor: 2,
    initiative: 7,
    movement: 3,
    range: 3,
    color: 0xa98bff,
    portrait: 'assets/game_icons/witch-face.svg',
    blurb: 'A dream given shape by the mist of Lake Bala. She fights from afar, bending wind and sleep.',
  },
  finella: {
    id: 'finella',
    name: 'Finella',
    title: 'Assassin',
    team: 'allies',
    health: 165,
    damage: 18,
    armor: 4,
    initiative: 10,
    movement: 4,
    range: 1,
    color: 0xe0b15a,
    portrait: 'assets/game_icons/hooded-assassin.svg',
    blurb: 'A knife in the dark. She strikes first, strikes hard, and steps out of reach.',
  },
  atlanta: {
    id: 'atlanta',
    name: 'Atlanta',
    title: 'Huntress',
    team: 'allies',
    health: 135,
    damage: 15,
    armor: 1,
    initiative: 8,
    movement: 3,
    range: 4,
    color: 0x63c98f,
    portrait: 'assets/game_icons/archer.svg',
    blurb: 'The swift huntress of the wild. Her arrows find every opening in the Torment.',
  },
  silencer: {
    id: 'silencer',
    name: 'Silencer',
    title: 'Torment footman',
    team: ENEMY_TEAM,
    health: 85,
    damage: 12,
    armor: 2,
    initiative: 6,
    movement: 3,
    range: 1,
    color: 0x8f2b3c,
    shape: 'spike',
    portrait: 'assets/game_icons/brutal-helm.svg',
  },
  spitebound: {
    id: 'spitebound',
    name: 'Spitebound',
    title: 'Torment archer',
    team: ENEMY_TEAM,
    health: 65,
    damage: 11,
    armor: 0,
    initiative: 5,
    movement: 2,
    range: 3,
    color: 0x7a2f86,
    shape: 'spire',
    portrait: 'assets/game_icons/devil-mask.svg',
  },
  brute: {
    id: 'brute',
    name: 'Sorrowbrute',
    title: 'Torment bulwark',
    team: ENEMY_TEAM,
    health: 150,
    damage: 20,
    armor: 4,
    initiative: 4,
    movement: 2,
    range: 1,
    color: 0x5a1f2a,
    shape: 'brute',
    portrait: 'assets/game_icons/horned-skull.svg',
  },
};

export const HEROINE_IDS = ['aislinn', 'finella', 'atlanta'];

// A heroine starts with three of her five cards. The other two are sold in the
// village market once she has joined the party.
export const STARTING_CARDS = {
  aislinn: ['mist-lance', 'veil-of-bran', 'dream-snare'],
  finella: ['crooked-blade', 'venom-kiss', 'blood-for-blood'],
  atlanta: ['hunters-mark', 'snare', 'golden-stag'],
};

// Honor (earned per kill) is spent to recruit the heroines who are not the
// starting one. Gold (earned from kills and victories) buys their cards.
export const RECRUIT_HONOR = {
  aislinn: 40,
  finella: 60,
  atlanta: 50,
};

export function cardPrice(card) {
  return card.cost * 30;
}

// Target kinds: enemy, ally, self, empty.
// min/max are hex distances from the caster (inclusive).
export const CARDS = [
  {
    id: 'mist-lance',
    heroine: 'aislinn',
    name: 'Mist Lance',
    cost: 1,
    icon: 'assets/game_icons/bolt-spell-cast.svg',
    rule: { kind: 'enemy', min: 2, max: 5 },
    effects: [{ type: 'damage', amount: 16, ignoreArmor: true }],
    text: 'Deal 16 damage at range 2–5, ignoring armour and wards.',
  },
  {
    id: 'veil-of-bran',
    heroine: 'aislinn',
    name: 'Veil of Bran',
    cost: 2,
    icon: 'assets/game_icons/magic-shield.svg',
    rule: { kind: 'ally', min: 0, max: 3 },
    effects: [{ type: 'ward', amount: 9, rounds: 2 }],
    text: 'An ally within 3 gains a 9-point ward for 2 rounds.',
  },
  {
    id: 'dream-snare',
    heroine: 'aislinn',
    name: 'Dream Snare',
    cost: 2,
    icon: 'assets/game_icons/dream-catcher.svg',
    rule: { kind: 'enemy', min: 2, max: 4 },
    effects: [
      { type: 'damage', amount: 6, ignoreArmor: false },
      { type: 'root', rounds: 1 },
    ],
    text: 'Deal 6 damage at range 2–4 and root the target for a turn.',
  },
  {
    id: 'wind-tales',
    heroine: 'aislinn',
    name: 'Wind Tales',
    cost: 1,
    icon: 'assets/game_icons/arrow-wings.svg',
    rule: { kind: 'ally', min: 1, max: 4 },
    effects: [{ type: 'haste', movement: 2 }],
    text: 'An ally within 4 gains 2 extra movement.',
  },
  {
    id: 'lullaby',
    heroine: 'aislinn',
    name: 'Lullaby',
    cost: 3,
    icon: 'assets/game_icons/sleepy.svg',
    rule: { kind: 'enemy', min: 1, max: 4 },
    effects: [{ type: 'volley', amount: 12, radius: 1 }],
    text: 'Deal 12 damage to the target and every enemy beside it.',
  },
  {
    id: 'crooked-blade',
    heroine: 'finella',
    name: 'Crooked Blade',
    cost: 1,
    icon: 'assets/game_icons/bowie-knife.svg',
    rule: { kind: 'enemy', min: 1, max: 1 },
    effects: [{ type: 'damage', amount: 22, ignoreArmor: false }],
    text: 'Deal 22 damage to an adjacent enemy.',
  },
  {
    id: 'step-between',
    heroine: 'finella',
    name: 'Step Between',
    cost: 1,
    icon: 'assets/game_icons/boot-prints.svg',
    rule: { kind: 'empty', min: 1, max: 3 },
    effects: [{ type: 'blink', distance: 3 }],
    text: 'Step to any empty hex within 3, ignoring the path.',
  },
  {
    id: 'venom-kiss',
    heroine: 'finella',
    name: 'Venom Kiss',
    cost: 2,
    icon: 'assets/game_icons/snake-bite.svg',
    rule: { kind: 'enemy', min: 1, max: 1 },
    effects: [
      { type: 'damage', amount: 8, ignoreArmor: false },
      { type: 'poison', damage: 6, rounds: 2 },
    ],
    text: 'Deal 8 damage and poison an adjacent enemy for 6 a turn for 2 rounds.',
  },
  {
    id: 'widows-due',
    heroine: 'finella',
    name: "Widow's Due",
    cost: 3,
    icon: 'assets/game_icons/hooded-assassin.svg',
    rule: { kind: 'enemy', min: 1, max: 1 },
    effects: [{ type: 'assassinate', healthy: 14, wounded: 30, threshold: 50 }],
    text: 'Deal 30 damage to an adjacent wounded enemy, or 14 if they are above half health.',
  },
  {
    id: 'blood-for-blood',
    heroine: 'finella',
    name: 'Blood for Blood',
    cost: 2,
    icon: 'assets/game_icons/bleeding-heart.svg',
    rule: { kind: 'self', min: 0, max: 0 },
    effects: [
      { type: 'heal', amount: 25 },
      { type: 'ward', amount: 5, rounds: 2 },
    ],
    text: 'Heal 25 health and gain a 5-point ward for 2 rounds.',
  },
  {
    id: 'piercing-shot',
    heroine: 'atlanta',
    name: 'Piercing Shot',
    cost: 2,
    icon: 'assets/game_icons/barbed-arrow.svg',
    rule: { kind: 'enemy', min: 2, max: 6 },
    effects: [{ type: 'line', amount: 14 }],
    text: 'Fire through an enemy at range 2–6, hitting every enemy on the line for 14.',
  },
  {
    id: 'hunters-mark',
    heroine: 'atlanta',
    name: "Hunter's Mark",
    cost: 1,
    icon: 'assets/game_icons/eye-target.svg',
    rule: { kind: 'enemy', min: 1, max: 6 },
    effects: [{ type: 'mark', bonus: 6, rounds: 2 }],
    text: 'Mark an enemy at range 1–6: they take 6 extra damage for 2 rounds.',
  },
  {
    id: 'snare',
    heroine: 'atlanta',
    name: 'Snare',
    cost: 1,
    icon: 'assets/game_icons/box-trap.svg',
    rule: { kind: 'enemy', min: 1, max: 4 },
    effects: [
      { type: 'damage', amount: 5, ignoreArmor: false },
      { type: 'root', rounds: 1 },
    ],
    text: 'Deal 5 damage at range 1–4 and root the target for a turn.',
  },
  {
    id: 'volley',
    heroine: 'atlanta',
    name: 'Volley',
    cost: 3,
    icon: 'assets/game_icons/arrow-flights.svg',
    rule: { kind: 'enemy', min: 2, max: 5 },
    effects: [{ type: 'volley', amount: 12, radius: 1 }],
    text: 'Deal 12 damage to an enemy at range 2–5 and every enemy beside them.',
  },
  {
    id: 'golden-stag',
    heroine: 'atlanta',
    name: 'Golden Stag',
    cost: 2,
    icon: 'assets/game_icons/deer-head.svg',
    rule: { kind: 'ally', min: 0, max: 4 },
    effects: [
      { type: 'heal', amount: 20 },
      { type: 'haste', movement: 1 },
    ],
    text: 'Heal an ally within 4 for 20 and grant 1 extra movement.',
  },
];

const CARD_BY_ID = new Map(CARDS.map((card) => [card.id, card]));

export function cardById(id) {
  const card = CARD_BY_ID.get(id);
  if (!card) throw new Error(`Unknown card: ${id}`);
  return card;
}

export function heroineDeck(character) {
  return CARDS.filter((card) => card.heroine === character).map((card) => card.id);
}

// The one level: the Torment massing in front of the gate.
export const ENCOUNTERS = [
  {
    index: 0,
    name: 'Their Hatred Takes Form',
    approach: 'The gate',
    subtitle:
      'The mist gathers beyond the wall, and the Torment comes to the gate. A Sorrowbrute wades out of it, and arrows follow. The village must hold.',
    enemies: [
      ['silencer', { column: 8, row: 3 }],
      ['silencer', { column: 10, row: 6 }],
      ['spitebound', { column: 10, row: 1 }],
      ['spitebound', { column: 10, row: 7 }],
      ['brute', { column: 9, row: 4 }],
    ],
  },
];

export const ALLY_STARTING_HEXES = [
  { column: 2, row: 2 },
  { column: 2, row: 4 },
  { column: 2, row: 6 },
];

export function encounterByIndex(index) {
  const encounter = ENCOUNTERS[index];
  if (!encounter) throw new Error(`Unknown encounter: ${index}`);
  return encounter;
}

/**
 * Build the immutable battle specification for an encounter. Each party entry is
 * a heroine id, or `{ character, cards }` when the player's owned deck is known.
 */
export function battleSpec(index, party = HEROINE_IDS) {
  const encounter = encounterByIndex(index);
  return {
    encounter: index,
    name: encounter.name,
    allies: party.map((entry, position) => {
      const { character, cards } =
        typeof entry === 'string' ? { character: entry, cards: undefined } : entry;
      return {
        character,
        cards,
        hex: { ...ALLY_STARTING_HEXES[position] },
      };
    }),
    enemies: encounter.enemies.map(([character, hex]) => ({
      character,
      hex: { ...hex },
    })),
  };
}
