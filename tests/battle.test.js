import { test } from 'bun:test';
import assert from 'node:assert/strict';

import { Battle, BattleError, FERVOR_MAX } from '../src/battle.js';
import {
  ENCOUNTERS,
  HEROINE_IDS,
  RECRUIT_HONOR,
  STARTING_CARDS,
  battleSpec,
  cardById,
  cardPrice,
  heroineDeck,
} from '../src/catalog.js';
import { GOLD_PER_KILL, GOLD_PER_VICTORY, HONOR_PER_KILL } from '../src/profile.js';
import { distance as hexDistance, fromKey } from '../src/hex.js';
import { Session } from '../src/session.js';

function battleWith(allies, enemies, seed = 7) {
  return new Battle({ encounter: 0, name: 'Test battle', allies, enemies }, seed);
}

function unitSpec(character, column, row) {
  return { character, hex: { column, row } };
}

function duel(heroine, enemy, heroineHex, enemyHex, seed = 7) {
  return battleWith([unitSpec(heroine, heroineHex.column, heroineHex.row)], [
    unitSpec(enemy, enemyHex.column, enemyHex.row),
  ], seed);
}

function give(battle, cardId) {
  const unit = battle.currentUnit();
  unit.hand = [cardId];
  unit.fervor = FERVOR_MAX;
  return unit;
}

function current(battle) {
  return battle.currentUnit();
}

function enemyOf(battle) {
  return battle.units.find((unit) => unit.team === 'torment');
}

// ------------------------------------------------------------------ dispatch

test('the round order follows initiative, highest first', () => {
  const battle = battleWith(
    [
      unitSpec('aislinn', 2, 8),
      unitSpec('finella', 4, 8),
      unitSpec('atlanta', 6, 8),
    ],
    [unitSpec('silencer', 4, 1)],
  );
  assert.deepEqual(
    battle.snapshot().turnOrder.map((entry) => entry.name),
    ['Finella', 'Atlanta', 'Aislinn', 'Silencer'],
  );
  assert.equal(current(battle).name, 'Finella');
  assert.equal(battle.snapshot().round, 1);
});

test('movement spends points, avoids occupied hexes, and respects the budget', () => {
  const battle = battleWith(
    [unitSpec('finella', 4, 8), unitSpec('aislinn', 4, 7)],
    [unitSpec('silencer', 4, 1)],
  );
  const finella = current(battle);
  const reachable = battle.reachableHexes(finella);
  const keys = new Set(reachable.map((cell) => `${cell.column},${cell.row}`));
  assert.ok(keys.has('3,8'));
  assert.ok(keys.has('4,7') === false, 'an occupied hex is not reachable');
  assert.ok(keys.has('4,5'), 'four movement points reach four rows down');

  battle.receive({ type: 'move', to: { column: 3, row: 8 } });
  assert.equal(finella.movementLeft, 3);
  assert.throws(
    () => battle.receive({ type: 'move', to: { column: 3, row: 4 } }),
    BattleError,
  );
});

test('a melee attack damages the target and provokes a single retaliation', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  const finella = current(battle);
  const silencer = enemyOf(battle);
  const events = battle.receive({ type: 'attack', target: silencer.id });

  assert.equal(silencer.health, 69, '18 damage minus 2 armour');
  assert.equal(finella.health, 163, 'half of 12 damage minus 4 armour');
  assert.ok(events.some((event) => event.type === 'retaliate'));
  assert.equal(current(battle).team, 'torment', 'attacking ends the turn');
});

test('attack events carry the attacker range for melee and ranged visuals', () => {
  const ranged = duel('atlanta', 'silencer', { column: 2, row: 8 }, { column: 2, row: 5 });
  const shot = ranged.receive({ type: 'attack', target: enemyOf(ranged).id });
  assert.equal(shot.find((event) => event.type === 'attack').range, 4);

  const melee = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  const blow = melee.receive({ type: 'attack', target: enemyOf(melee).id });
  assert.equal(blow.find((event) => event.type === 'attack').range, 1);
  assert.equal(blow.find((event) => event.type === 'retaliate').range, 1);
});

test('out-of-range attacks and enemy orders are rejected', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 6 });
  const silencer = enemyOf(battle);
  assert.throws(() => battle.receive({ type: 'attack', target: silencer.id }), BattleError);
  battle.receive({ type: 'endTurn' });
  assert.equal(current(battle).team, 'torment');
  assert.throws(
    () => battle.receive({ type: 'endTurn', unit: silencer.id }),
    BattleError,
  );
  assert.equal(battle.needsEnemyTurn(), true);
});

test('the player cannot move after ending the turn', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 1 });
  battle.receive({ type: 'endTurn' });
  assert.throws(
    () => battle.receive({ type: 'move', unit: 1, to: { column: 3, row: 8 } }),
    BattleError,
  );
});

// --------------------------------------------------------------------- cards

test('Mist Lance ignores armour and costs one fervor', () => {
  const battle = duel('aislinn', 'silencer', { column: 2, row: 8 }, { column: 2, row: 5 });
  const aislinn = give(battle, 'mist-lance');
  const silencer = enemyOf(battle);
  const events = battle.receive({ type: 'playCard', handIndex: 0, target: silencer.hex });

  assert.equal(silencer.health, 69);
  assert.equal(aislinn.fervor, FERVOR_MAX - 1);
  assert.equal(aislinn.hand.length, 0);
  assert.equal(aislinn.discard.length, 1);
  assert.ok(events.some((event) => event.type === 'damage' && event.amount === 16));
});

test('Veil of Bran wards an ally and dream snare roots and damages', () => {
  const battle = duel('aislinn', 'silencer', { column: 2, row: 8 }, { column: 2, row: 6 });
  const aislinn = give(battle, 'veil-of-bran');
  battle.receive({ type: 'playCard', handIndex: 0, target: aislinn.hex });
  assert.equal(aislinn.ward, 9);
  assert.ok(aislinn.wardRounds >= 1);

  const snareBattle = duel('aislinn', 'silencer', { column: 2, row: 8 }, { column: 2, row: 6 });
  give(snareBattle, 'dream-snare');
  const silencer = enemyOf(snareBattle);
  snareBattle.receive({ type: 'playCard', handIndex: 0, target: silencer.hex });
  assert.equal(silencer.health, 81, '6 damage minus 2 armour');
  assert.equal(silencer.rooted, 1);

  snareBattle.runEnemyTurn();
  assert.deepEqual(silencer.hex, { column: 2, row: 6 }, 'a rooted unit cannot advance');
  assert.equal(silencer.rooted, 0, 'root expires after the rooted turn');
});

test('poison ticks at the start of the victim turn and ignores armour', () => {
  const battle = duel('finella', 'brute', { column: 4, row: 8 }, { column: 4, row: 7 });
  give(battle, 'venom-kiss');
  const brute = enemyOf(battle);
  const events = battle.receive({ type: 'playCard', handIndex: 0, target: brute.hex });
  assert.equal(brute.health, 140, '8 damage minus 4 armour, then a 6-point poison tick');
  assert.ok(
    events.some((event) => event.type === 'damage' && event.amount === 6 && event.source === 'poison'),
  );
  assert.equal(brute.poison, 6);

  battle.runEnemyTurn();
  assert.equal(brute.health, 135, 'Finella retaliates for half her damage');
});

test('Hunter’s Mark increases all damage taken while it lasts', () => {
  const battle = duel('atlanta', 'silencer', { column: 2, row: 8 }, { column: 2, row: 5 });
  give(battle, 'hunters-mark');
  const silencer = enemyOf(battle);
  battle.receive({ type: 'playCard', handIndex: 0, target: silencer.hex });
  assert.equal(silencer.marked, 6);
  battle.damageUnit(silencer, 10);
  assert.equal(silencer.health, 71, '10 - 2 armour + 6 mark');
});

test('Step Between teleports without a path', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 1 });
  const finella = give(battle, 'step-between');
  battle.receive({ type: 'playCard', handIndex: 0, target: { column: 4, row: 5 } });
  assert.deepEqual(finella.hex, { column: 4, row: 5 });
  assert.equal(finella.hand.length, 0);
});

test('Piercing Shot hits every enemy on the line', () => {
  const battle = battleWith(
    [unitSpec('atlanta', 2, 8)],
    [unitSpec('silencer', 2, 6), unitSpec('silencer', 2, 5)],
  );
  give(battle, 'piercing-shot');
  battle.receive({ type: 'playCard', handIndex: 0, target: { column: 2, row: 5 } });
  for (const enemy of battle.livingUnits('torment')) {
    assert.equal(enemy.health, 71, '14 piercing damage ignores armour');
  }
});

test('Volley splashes onto enemies beside the target', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 2, 8)],
    [unitSpec('silencer', 2, 5), unitSpec('silencer', 3, 5)],
  );
  give(battle, 'lullaby');
  battle.receive({ type: 'playCard', handIndex: 0, target: { column: 2, row: 5 } });
  for (const enemy of battle.livingUnits('torment')) {
    assert.equal(enemy.health, 75, '12 damage minus 2 armour');
  }
});

test("Widow's Due punishes wounded targets", () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  give(battle, 'widows-due');
  const silencer = enemyOf(battle);
  silencer.health = 30;
  battle.receive({ type: 'playCard', handIndex: 0, target: silencer.hex });
  assert.equal(silencer.health, 2, '30 damage minus 2 armour');

  const healthyBattle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  give(healthyBattle, 'widows-due');
  const healthy = enemyOf(healthyBattle);
  healthyBattle.receive({ type: 'playCard', handIndex: 0, target: healthy.hex });
  assert.equal(healthy.health, 73, '14 damage minus 2 armour');
});

test('Blood for Blood heals its caster and wards them', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 1 });
  const finella = give(battle, 'blood-for-blood');
  finella.health = 100;
  battle.receive({ type: 'playCard', handIndex: 0 });
  assert.equal(finella.health, 125);
  assert.equal(finella.ward, 5);
});

test('Wind Tales grants movement to an ally at the start of their turn', () => {
  const battle = battleWith(
    [unitSpec('finella', 4, 8), unitSpec('aislinn', 2, 8)],
    [unitSpec('silencer', 4, 1)],
  );
  battle.receive({ type: 'endTurn' });
  assert.equal(current(battle).name, 'Aislinn');
  const finella = battle.units.find((unit) => unit.name === 'Finella');
  give(battle, 'wind-tales');
  battle.receive({ type: 'playCard', handIndex: 0, target: finella.hex });
  assert.equal(finella.haste, 2);

  battle.runEnemyTurn();
  assert.equal(current(battle).name, 'Finella');
  assert.equal(finella.movementLeft, 6, '4 base movement plus 2 from the card');
});

test('cards cannot be played without fervor or a legal target', () => {
  const battle = duel('aislinn', 'silencer', { column: 2, row: 8 }, { column: 2, row: 1 });
  const aislinn = give(battle, 'mist-lance');
  aislinn.fervor = 0;
  assert.throws(
    () => battle.receive({ type: 'playCard', handIndex: 0, target: { column: 2, row: 5 } }),
    BattleError,
  );
  aislinn.fervor = 6;
  assert.throws(
    () => battle.receive({ type: 'playCard', handIndex: 0, target: { column: 2, row: 5 } }),
    BattleError,
    'range 6 is outside Mist Lance',
  );
});

test('the deck reshuffles its discard pile when empty', () => {
  const battle = duel('aislinn', 'silencer', { column: 2, row: 8 }, { column: 2, row: 1 });
  const aislinn = current(battle);
  aislinn.hand = [];
  aislinn.deck = [];
  aislinn.discard = ['mist-lance'];
  battle.drawCards(aislinn, 1);
  assert.deepEqual(aislinn.hand, ['mist-lance']);
  assert.equal(aislinn.deck.length, 0);
  assert.equal(aislinn.discard.length, 0);
});

test('cardTargets only lists legal targets', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 2, 8)],
    [unitSpec('silencer', 2, 5), unitSpec('silencer', 2, 1)],
  );
  const aislinn = give(battle, 'mist-lance');
  const targets = battle.cardTargets(0);
  assert.ok(targets.some((cell) => cell.column === 2 && cell.row === 5));
  assert.ok(!targets.some((cell) => cell.column === 2 && cell.row === 1));
  assert.ok(aislinn.fervor >= cardById('mist-lance').cost);
});

// --------------------------------------------------------------- end of fight

test('victory is declared when the last enemy falls', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  const silencer = enemyOf(battle);
  silencer.health = 1;
  battle.receive({ type: 'attack', target: silencer.id });
  assert.equal(battle.outcome, 'victory');
  assert.equal(battle.current, null);
});

test('defeat is declared when the last heroine falls', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  const finella = current(battle);
  battle.damageUnit(finella, 999);
  battle.checkOutcome();
  assert.equal(battle.outcome, 'defeat');
});

function skipToEnemyTurn(battle) {
  for (let guard = 0; guard < 10 && !battle.needsEnemyTurn(); guard += 1) {
    battle.receive({ type: 'endTurn' });
  }
  assert.equal(battle.needsEnemyTurn(), true, 'the enemy should be acting');
}

test('an enemy advances toward the nearest heroine and attacks in range', () => {
  const battle = duel('aislinn', 'brute', { column: 2, row: 8 }, { column: 2, row: 5 });
  battle.receive({ type: 'endTurn' });
  assert.equal(battle.needsEnemyTurn(), true);
  battle.runEnemyTurn();
  const brute = battle.units.find((unit) => unit.team === 'torment');
  const aislinn = battle.units.find((unit) => unit.team === 'allies');
  assert.equal(brute.hex.row, 7, 'two movement points carry the brute to the front row');
  assert.equal(hexDistance(brute.hex, aislinn.hex), 1);
  assert.equal(aislinn.health, 132, '20 damage minus 2 armour');
});

test('enemies focus the wounded heroine they can reach', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 2, 8), unitSpec('finella', 6, 8)],
    [unitSpec('silencer', 4, 6)],
  );
  const aislinn = battle.units.find((unit) => unit.name === 'Aislinn');
  const finella = battle.units.find((unit) => unit.name === 'Finella');
  aislinn.health = 20;

  skipToEnemyTurn(battle);
  battle.runEnemyTurn();

  assert.ok(aislinn.health < 20, 'the wounded heroine is the preferred target');
  assert.equal(finella.health, finella.maxHealth, 'the healthy heroine is ignored');
});

test('ranged enemies back off to the far edge of their range', () => {
  const battle = duel('finella', 'spitebound', { column: 4, row: 8 }, { column: 4, row: 7 });
  const finella = battle.units.find((unit) => unit.name === 'Finella');
  const spitebound = battle.units.find((unit) => unit.team === 'torment');

  skipToEnemyTurn(battle);
  battle.runEnemyTurn();

  assert.equal(
    hexDistance(spitebound.hex, finella.hex),
    spitebound.range,
    'the archer retreats to the far edge of its range instead of staying in melee',
  );
  assert.ok(finella.health < finella.maxHealth, 'the archer still attacks after repositioning');
});

test('enemies finish a heroine when one blow would break her', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 4, 8), unitSpec('finella', 4, 6)],
    [unitSpec('brute', 4, 7)],
  );
  const aislinn = battle.units.find((unit) => unit.name === 'Aislinn');
  const finella = battle.units.find((unit) => unit.name === 'Finella');
  aislinn.health = 18; // 20 damage minus 2 armour is exactly lethal
  finella.health = 17; // 20 damage minus 4 armour would leave her standing

  skipToEnemyTurn(battle);
  battle.runEnemyTurn();

  assert.equal(aislinn.health, 0, 'the killable heroine is finished');
  assert.equal(finella.health, 17, 'the blow is not wasted on a survivor');
});

test('an enemy strikes from reach instead of chasing a distant wounded heroine', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 4, 7), unitSpec('finella', 4, 1)],
    [unitSpec('silencer', 4, 6)],
  );
  const aislinn = battle.units.find((unit) => unit.name === 'Aislinn');
  const finella = battle.units.find((unit) => unit.name === 'Finella');
  finella.health = 20;

  skipToEnemyTurn(battle);
  const silencer = battle.currentUnit();
  const position = { ...silencer.hex };
  battle.runEnemyTurn();

  assert.deepEqual(silencer.hex, position, 'the enemy does not walk away from a free hit');
  assert.ok(aislinn.health < aislinn.maxHealth, 'the reachable heroine is attacked');
  assert.equal(finella.health, 20, 'the distant wounded heroine is ignored this turn');
});

test('a ranged enemy holds the edge of its range instead of shuffling', () => {
  const battle = duel('finella', 'spitebound', { column: 4, row: 8 }, { column: 4, row: 5 });
  const spitebound = battle.units.find((unit) => unit.team === 'torment');
  const position = { ...spitebound.hex };

  for (let turn = 0; turn < 3; turn += 1) {
    skipToEnemyTurn(battle);
    battle.runEnemyTurn();
    assert.deepEqual(spitebound.hex, position, 'a firing position at maximum range is kept');
  }
});

test('a ranged enemy leaves melee reach without losing its target', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 4, 9), unitSpec('finella', 5, 6)],
    [unitSpec('spitebound', 4, 6)],
  );
  const aislinn = battle.units.find((unit) => unit.name === 'Aislinn');
  const finella = battle.units.find((unit) => unit.name === 'Finella');
  const spitebound = battle.units.find((unit) => unit.team === 'torment');

  skipToEnemyTurn(battle);
  battle.runEnemyTurn();

  assert.equal(
    hexDistance(spitebound.hex, aislinn.hex),
    spitebound.range,
    'the archer stays at the far edge of its range',
  );
  assert.ok(hexDistance(spitebound.hex, finella.hex) > 1, 'and out of the assassin’s melee reach');
  assert.ok(aislinn.health < aislinn.maxHealth, 'the repositioned archer still fires');
});

test('an enemy paths around a blocking unit instead of stalling', () => {
  const battle = battleWith(
    [unitSpec('aislinn', 4, 5)],
    [unitSpec('brute', 4, 8), unitSpec('brute', 4, 7)],
  );
  const aislinn = battle.units.find((unit) => unit.name === 'Aislinn');
  const acting = battle.unitAt({ column: 4, row: 8 });
  const blocker = battle.unitAt({ column: 4, row: 7 });

  skipToEnemyTurn(battle);
  assert.equal(battle.currentUnit().id, acting.id, 'the unblocked brute acts first');
  battle.runEnemyTurn();

  assert.equal(hexDistance(acting.hex, aislinn.hex), 1, 'the brute routes around its ally');
  assert.deepEqual(blocker.hex, { column: 4, row: 7 }, 'the blocker stays put');
  assert.ok(aislinn.health < aislinn.maxHealth, 'the detour still ends in an attack');
});

// ------------------------------------------------------------------- session

/** Kill every Torment unit, then settle the battle the way a real victory does. */
function winBattle(session) {
  for (const unit of session.battle.units) {
    if (unit.team === 'torment') unit.health = 0;
  }
  session.battle.checkOutcome();
  session.settle();
}

test('a new game starts in the village with the chosen heroine and her starting cards', () => {
  const session = new Session(42);
  assert.equal(session.screen, 'title');
  session.receive({ type: 'newGame', starter: 'finella' });
  assert.equal(session.screen, 'village');
  assert.deepEqual(session.profile.party, ['finella']);
  assert.deepEqual(session.profile.cards.finella, STARTING_CARDS.finella);
  assert.equal(session.profile.honor, 0);
  assert.equal(session.profile.gold, 0);
});

test('starting cards are a strict subset of a heroine’s deck', () => {
  for (const id of HEROINE_IDS) {
    const deck = heroineDeck(id);
    assert.ok(STARTING_CARDS[id].length < deck.length, `${id} starts with fewer cards`);
    for (const cardId of STARTING_CARDS[id]) assert.ok(deck.includes(cardId));
  }
});

test('battles fight with the owned cards, and kills plus victory pay out', () => {
  const session = new Session(42);
  session.receive({ type: 'newGame', starter: 'aislinn' });
  session.start(0);
  assert.equal(session.screen, 'battle');
  assert.equal(session.battle.units.filter((unit) => unit.team === 'allies').length, 1);
  const hero = session.battle.units.find((unit) => unit.team === 'allies');
  assert.deepEqual(
    [...hero.hand, ...hero.deck].sort(),
    [...STARTING_CARDS.aislinn].sort(),
  );

  winBattle(session);
  const kills = ENCOUNTERS[0].enemies.length;
  assert.equal(session.screen, 'result');
  assert.equal(session.outcome, 'victory');
  assert.equal(session.rewards.kills, kills);
  assert.equal(session.profile.honor, kills * HONOR_PER_KILL);
  assert.equal(session.profile.gold, kills * GOLD_PER_KILL + GOLD_PER_VICTORY);
});

test('kills pay honor even when the battle is lost', () => {
  const session = new Session(7);
  session.receive({ type: 'newGame', starter: 'atlanta' });
  session.start(0);
  const enemy = session.battle.units.find((unit) => unit.team === 'torment');
  enemy.health = 0;
  session.battle.finish('defeat');
  session.settle();
  assert.equal(session.outcome, 'defeat');
  assert.equal(session.profile.honor, HONOR_PER_KILL);
  assert.equal(session.profile.gold, GOLD_PER_KILL, 'a defeat pays no victory gold');
});

test('retry rebuilds the same encounter with the same party', () => {
  const session = new Session(7);
  session.receive({ type: 'newGame', starter: 'aislinn' });
  session.start(0);
  const firstSerial = session.serial;
  session.battle.finish('defeat');
  session.settle();
  session.receive({ type: 'retry' });
  assert.equal(session.screen, 'battle');
  assert.equal(session.encounterIndex, 0);
  assert.equal(session.serial, firstSerial + 1);
  assert.equal(session.battle.units.filter((unit) => unit.team === 'allies').length, 1);
});

test('recruiting spends honor and the new heroine joins with her starting cards', () => {
  const session = new Session(5);
  session.receive({ type: 'newGame', starter: 'aislinn' });
  assert.throws(() => session.receive({ type: 'recruit', heroine: 'finella' }), /honor/);

  session.profile.honor = RECRUIT_HONOR.finella;
  session.receive({ type: 'recruit', heroine: 'finella' });
  assert.equal(session.profile.honor, 0);
  assert.deepEqual(session.profile.party, ['aislinn', 'finella']);
  assert.deepEqual(session.profile.cards.finella, STARTING_CARDS.finella);
  assert.throws(() => session.receive({ type: 'recruit', heroine: 'finella' }), /already/);

  session.start(0);
  assert.equal(session.battle.units.filter((unit) => unit.team === 'allies').length, 2);
});

test('the market sells only unowned cards of recruited heroines, for gold', () => {
  const session = new Session(5);
  session.receive({ type: 'newGame', starter: 'aislinn' });
  assert.throws(
    () => session.receive({ type: 'buy', card: 'widows-due' }),
    /Recruit finella/,
  );

  session.profile.gold = 1000;
  assert.throws(
    () => session.receive({ type: 'buy', card: 'mist-lance' }),
    /already owned/,
  );

  session.receive({ type: 'buy', card: 'wind-tales' });
  assert.ok(session.profile.cards.aislinn.includes('wind-tales'));
  assert.equal(session.profile.gold, 1000 - cardPrice(cardById('wind-tales')));

  session.profile.gold = 0;
  assert.throws(() => session.receive({ type: 'buy', card: 'lullaby' }), /costs/);
});

test('a battle saved mid-fight resumes exactly where it stopped', () => {
  const session = new Session(21);
  session.receive({ type: 'newGame', starter: 'atlanta' });
  session.start(0);
  session.receive({ type: 'battle', command: { type: 'endTurn' } });
  while (session.needsEnemyTurn()) session.enemyAct();

  const saved = JSON.parse(JSON.stringify(session.serialize()));
  const resumed = new Session(1);
  resumed.load(saved);
  assert.equal(resumed.screen, 'battle');
  assert.deepEqual(resumed.battle.snapshot(), session.battle.snapshot());

  // Both sides keep the same random sequence, so the next actions agree.
  const playOn = (target) => {
    const events = [];
    for (let step = 0; step < 60 && !target.battle.outcome; step += 1) {
      if (target.needsEnemyTurn()) {
        events.push(...target.enemyAct());
      } else {
        target.receive({ type: 'battle', command: { type: 'endTurn' } });
      }
    }
    return events.map((event) => event.type).join(',');
  };
  assert.equal(playOn(resumed), playOn(session));
});

test('only the village and a battle can be saved', () => {
  const session = new Session(3);
  assert.equal(session.canSave(), false, 'no save on the title screen');
  session.receive({ type: 'newGame', starter: 'finella' });
  assert.equal(session.canSave(), true);
  session.start(0);
  winBattle(session);
  assert.equal(session.canSave(), false, 'no save on the result screen');
});

test('loading rejects saves from another version and damaged battles', () => {
  const session = new Session(3);
  session.receive({ type: 'newGame', starter: 'finella' });
  const state = session.serialize();
  assert.throws(() => new Session().load({ ...state, version: 99 }), /different version/);
  assert.throws(
    () => new Session().load({ ...state, screen: 'battle', battle: null }),
    /damaged/,
  );
  assert.throws(
    () => new Session().load({ ...state, profile: { ...state.profile, party: ['nobody'] } }),
    /damaged/,
  );
});

test('battle snapshots expose the active hand and reachable hexes', () => {
  const session = new Session(9);
  session.receive({ type: 'newGame', starter: 'finella' });
  session.start(0);
  const snapshot = session.snapshot();
  assert.equal(snapshot.screen, 'battle');
  assert.equal(snapshot.battle.hand.length, STARTING_CARDS.finella.length, 'the starting cards fill the hand');
  assert.ok(snapshot.battle.reachable.length > 0);
  assert.equal(snapshot.battle.fervor, 4, 'starts at 2 and gains 2 on the first turn');
  assert.ok(snapshot.battle.log.length > 0);
});

// ------------------------------------------------------------ integration

test('the encounter builds a legal battle for every heroine who can take the field', () => {
  for (const heroine of HEROINE_IDS) {
    const battle = new Battle(battleSpec(0, [heroine]), 11);
    assert.equal(battle.encounter, 0);
    assert.equal(battle.livingUnits('allies').length, 1);
    assert.ok(battle.livingUnits('torment').length >= 2);
    assert.ok(battle.snapshot().turnOrder.length >= 3);
  }
  const full = new Battle(battleSpec(0), 11);
  assert.equal(full.livingUnits('allies').length, 3);
});

function playSimpleTurn(battle) {
  const unit = battle.currentUnit();
  const targets = battle.attackTargets(unit);
  if (targets.length > 0) {
    battle.receive({ type: 'attack', target: targets[0].id });
    return;
  }
  const enemies = battle.livingUnits('torment');
  const nearest = enemies.reduce((best, enemy) =>
    hexDistance(unit.hex, enemy.hex) < hexDistance(unit.hex, best.hex) ? enemy : best,
  );
  const reachable = battle.reachable(unit);
  let destination = null;
  let bestDistance = hexDistance(unit.hex, nearest.hex);
  for (const key of reachable.keys()) {
    const cell = fromKey(key);
    const gap = hexDistance(cell, nearest.hex);
    if (gap < bestDistance) {
      bestDistance = gap;
      destination = cell;
    }
  }
  if (destination) battle.receive({ type: 'move', to: destination });
  else battle.receive({ type: 'endTurn' });
}

test('a whole encounter can be played to a result without stalling', () => {
  const battle = new Battle(battleSpec(0), 3);
  for (let step = 0; step < 400 && !battle.outcome; step += 1) {
    if (battle.needsEnemyTurn()) {
      battle.runEnemyTurn();
      continue;
    }
    playSimpleTurn(battle);
  }
  assert.ok(battle.outcome, 'the battle should settle within the round limit');
});

test('enemy turns always take an available attack across many seeds', () => {
  for (let encounter = 0; encounter < ENCOUNTERS.length; encounter += 1) {
    for (let seed = 1; seed <= 12; seed += 1) {
      const battle = new Battle(battleSpec(encounter), seed);
      let enemyTurns = 0;
      for (let step = 0; step < 600 && !battle.outcome; step += 1) {
        if (!battle.needsEnemyTurn()) {
          playSimpleTurn(battle);
          continue;
        }
        const unit = battle.currentUnit();
        const couldAttack = battle.attackTargets(unit).length > 0;
        const before = { ...unit.hex };
        const events = battle.runEnemyTurn();
        enemyTurns += 1;
        const attacked = events.some((event) => event.type === 'attack');
        const moved = events.some((event) => event.type === 'move');
        if (couldAttack) {
          assert.equal(
            attacked,
            true,
            `${unit.name} passed up an attack (encounter ${encounter}, seed ${seed})`,
          );
        }
        if (moved) {
          assert.ok(
            hexDistance(before, unit.hex) > 0,
            `${unit.name} spent a turn moving in place (encounter ${encounter}, seed ${seed})`,
          );
        }
      }
      assert.ok(
        battle.outcome,
        `encounter ${encounter} seed ${seed} did not settle`,
      );
      assert.ok(enemyTurns > 0, 'the Torment should get a turn');
    }
  }
});

test('simultaneous elimination is a draw, not a victory', () => {
  const battle = duel('finella', 'silencer', { column: 4, row: 8 }, { column: 4, row: 7 });
  battle.damageUnit(current(battle), 999);
  battle.damageUnit(enemyOf(battle), 999);
  battle.checkOutcome();
  assert.equal(battle.outcome, 'draw');
});
