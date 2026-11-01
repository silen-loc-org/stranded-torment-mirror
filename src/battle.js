// Headless turn-based tactics engine.
//
// A battle is a sequence of rounds. Every living unit acts once per round in
// initiative order. A unit may move, then perform one action: a basic attack or
// an ability card. Attacking or playing a card ends that unit's turn.

import * as hex from './hex.js';
import { CHARACTERS, cardById, heroineDeck } from './catalog.js';

export const MAX_ROUNDS = 20;
export const FERVOR_MAX = 6;
export const FERVOR_START = 2;
export const FERVOR_PER_TURN = 2;
export const HAND_START = 3;
export const HAND_MAX = 6;

// Weights for the Torment's targeting and positioning. Keeping them together
// makes the tactics legible and keeps balance tuning in one place.
const ENEMY_TACTICS = Object.freeze({
  wounded: 600, // reward finishing a heroine who is already hurt
  hitsToKill: 10, // prefer the heroine that takes fewest blows to break
  threatDamage: 7, // dangerous heroines are worth removing early
  threatRange: 5, // reach makes a heroine more dangerous
  armor: 9, // tough heroines are less attractive targets
  ward: 8,
  distance: 12, // per hex from the cell being judged
  reach: 1200, // never pass up a hit this turn
  kill: 2600, // finish a heroine when the blow would land
  retaliation: 3, // per point of expected counter-damage
  attack: 10000, // a cell that can attack beats one that cannot
  kite: 22, // per hex inside a ranged unit's reach
  meleeExposure: 16, // per adjacent melee heroine a ranged unit backs into
  approach: 100, // per hex of walking distance
  moveCost: 2,
  hysteresis: 6, // only reposition for a meaningful gain
});

export class BattleError extends Error {
  constructor(message) {
    super(message);
    this.name = 'BattleError';
  }
}

class Rng {
  constructor(seed) {
    this.state = (Number(seed) >>> 0) || 0x9e3779b9;
  }

  next() {
    this.state = (Math.imul(this.state, 1664525) + 1013904223) >>> 0;
    return this.state;
  }

  shuffle(values) {
    for (let index = values.length - 1; index > 0; index -= 1) {
      const swap = this.next() % (index + 1);
      [values[index], values[swap]] = [values[swap], values[index]];
    }
    return values;
  }
}

function makeUnit(spec, id, rng) {
  const template = CHARACTERS[spec.character];
  if (!template) throw new BattleError(`Unknown character: ${spec.character}`);
  let deck = [];
  const hand = [];
  if (template.team === 'allies') {
    // A heroine fights with the cards the player owns, or her full deck when
    // no collection is given.
    const owned = spec.cards ?? heroineDeck(template.id);
    for (const cardId of owned) cardById(cardId);
    deck = rng.shuffle([...owned]);
  }
  return {
    id,
    character: template.id,
    name: template.name,
    title: template.title,
    team: template.team,
    health: template.health,
    maxHealth: template.health,
    damage: template.damage,
    armor: template.armor,
    initiative: template.initiative,
    movement: template.movement,
    range: template.range,
    color: template.color,
    shape: template.shape ?? 'heroine',
    hex: { ...spec.hex },
    ward: 0,
    wardRounds: 0,
    poison: 0,
    poisonRounds: 0,
    marked: 0,
    markedRounds: 0,
    rooted: 0,
    haste: 0,
    movementLeft: 0,
    hasActed: false,
    retaliated: false,
    fervor: template.team === 'allies' ? FERVOR_START : 0,
    deck,
    hand,
    discard: [],
  };
}

export class Battle {
  constructor(spec, seed = 1) {
    if (!spec || !Array.isArray(spec.allies) || !Array.isArray(spec.enemies)) {
      throw new BattleError('A battle needs both sides.');
    }
    if (spec.allies.length === 0 || spec.enemies.length === 0) {
      throw new BattleError('Both sides need at least one unit.');
    }

    this.encounter = spec.encounter ?? 0;
    this.encounterName = spec.name ?? 'Battle';
    this.rng = new Rng(seed);
    this.units = [];
    this.events = [];
    this.version = 0;
    this.round = 0;
    this.order = [];
    this.turnIndex = 0;
    this.current = null;
    this.outcome = null;
    this.logLines = [];

    const seen = new Set();
    let id = 1;
    for (const unitSpec of [...spec.allies, ...spec.enemies]) {
      if (!hex.makeHex(unitSpec.hex.column, unitSpec.hex.row)) {
        throw new BattleError('A unit stands outside the arena.');
      }
      const occupied = hex.key(unitSpec.hex);
      if (seen.has(occupied)) throw new BattleError('Two units share a hex.');
      seen.add(occupied);
      this.units.push(makeUnit(unitSpec, id, this.rng));
      id += 1;
    }
    const allies = this.units.filter((unit) => unit.team === 'allies');
    for (const ally of allies) this.drawCards(ally, HAND_START);

    this.log(`${this.encounterName} — the battle begins.`);
    this.nextActor();
  }

  /**
   * A plain, JSON-safe copy of the battle, enough to resume it exactly: the
   * seeded shuffle state, every unit, the turn order and the chronicle.
   */
  toState() {
    return {
      encounter: this.encounter,
      encounterName: this.encounterName,
      rng: this.rng.state,
      units: structuredClone(this.units),
      version: this.version,
      round: this.round,
      order: [...this.order],
      turnIndex: this.turnIndex,
      current: this.current,
      outcome: this.outcome,
      logLines: [...this.logLines],
    };
  }

  /** Rebuild a battle from `toState()` output without replaying its history. */
  static fromState(state) {
    if (!state || !Array.isArray(state.units) || state.units.length === 0) {
      throw new BattleError('The saved battle is damaged.');
    }
    for (const unit of state.units) {
      if (!CHARACTERS[unit.character]) throw new BattleError('The saved battle is damaged.');
      for (const cardId of [...unit.hand, ...unit.deck, ...unit.discard]) cardById(cardId);
    }
    const battle = Object.create(Battle.prototype);
    battle.encounter = state.encounter;
    battle.encounterName = state.encounterName;
    battle.rng = new Rng(state.rng);
    battle.units = structuredClone(state.units);
    battle.events = [];
    battle.version = state.version;
    battle.round = state.round;
    battle.order = [...state.order];
    battle.turnIndex = state.turnIndex;
    battle.current = state.current;
    battle.outcome = state.outcome;
    battle.logLines = [...state.logLines];
    return battle;
  }

  // ---------------------------------------------------------------- queries

  unit(id) {
    return this.units.find((candidate) => candidate.id === id) ?? null;
  }

  currentUnit() {
    return this.current === null ? null : this.unit(this.current);
  }

  livingUnits(team = null) {
    return this.units.filter(
      (unit) => unit.health > 0 && (team === null || unit.team === team),
    );
  }

  unitAt(hexSlot) {
    if (!hexSlot) return null;
    return (
      this.livingUnits().find((unit) => hex.sameHex(unit.hex, hexSlot)) ?? null
    );
  }

  isPlayerTurn() {
    const unit = this.currentUnit();
    return Boolean(unit && unit.team === 'allies' && !this.outcome);
  }

  needsEnemyTurn() {
    const unit = this.currentUnit();
    return Boolean(unit && unit.team !== 'allies' && !this.outcome);
  }

  // --------------------------------------------------------------- internal

  emit(event) {
    this.events.push(event);
    this.version += 1;
  }

  drainEvents() {
    const drained = this.events;
    this.events = [];
    return drained;
  }

  log(line) {
    this.logLines.push(line);
    if (this.logLines.length > 60) this.logLines.shift();
  }

  drawCards(unit, count) {
    for (let drawn = 0; drawn < count; drawn += 1) {
      if (unit.hand.length >= HAND_MAX) break;
      if (unit.deck.length === 0) {
        unit.deck = this.rng.shuffle(unit.discard);
        unit.discard = [];
      }
      if (unit.deck.length === 0) break;
      unit.hand.push(unit.deck.pop());
    }
  }

  occupied(hexSlot, exceptId = null) {
    return this.livingUnits().some(
      (unit) => unit.id !== exceptId && hex.sameHex(unit.hex, hexSlot),
    );
  }

  checkOutcome() {
    if (this.outcome) return;
    const allies = this.livingUnits('allies').length > 0;
    const enemies = this.livingUnits('torment').length > 0;
    if (!allies && !enemies) this.finish('draw');
    else if (!enemies) this.finish('victory');
    else if (!allies) this.finish('defeat');
  }

  finish(outcome) {
    if (this.outcome) return;
    this.outcome = outcome;
    this.current = null;
    this.emit({ type: 'finished', outcome });
    const line =
      outcome === 'victory'
        ? 'The Torment breaks. Victory.'
        : outcome === 'defeat'
          ? 'The heroines fall silent. Defeat.'
          : 'Neither side yields. The battle is a draw.';
    this.log(line);
  }

  nextActor() {
    for (let guard = 0; guard < 1000; guard += 1) {
      if (this.outcome) {
        this.current = null;
        return;
      }
      this.turnIndex += 1;
      if (this.turnIndex >= this.order.length) {
        this.round += 1;
        if (this.round > MAX_ROUNDS) {
          this.finish('draw');
          return;
        }
        this.order = this.livingUnits()
          .sort((left, right) => right.initiative - left.initiative || left.id - right.id)
          .map((unit) => unit.id);
        for (const unit of this.units) unit.retaliated = false;
        this.turnIndex = 0;
        this.emit({ type: 'round', round: this.round });
        this.log(`Round ${this.round}.`);
      }
      const id = this.order[this.turnIndex];
      const unit = this.unit(id);
      if (!unit || unit.health <= 0) continue;
      if (this.beginTurn(unit)) return;
    }
  }

  beginTurn(unit) {
    this.current = unit.id;
    unit.movementLeft = unit.rooted > 0 ? 0 : unit.movement + unit.haste;
    unit.haste = 0;
    unit.hasActed = false;

    if (unit.team === 'allies') {
      unit.fervor = Math.min(FERVOR_MAX, unit.fervor + FERVOR_PER_TURN);
      this.drawCards(unit, 1);
    }

    this.emit({ type: 'turn', unit: unit.id });
    this.log(`${unit.name} acts.`);

    if (unit.poisonRounds > 0) {
      this.emit({ type: 'status', unit: unit.id, status: 'poison' });
      this.damageUnit(unit, unit.poison, { ignoreArmor: true, source: 'poison' });
      unit.poisonRounds -= 1;
      if (unit.poisonRounds === 0) unit.poison = 0;
      if (unit.health <= 0) {
        this.checkOutcome();
        return false;
      }
    }
    return true;
  }

  endTurn() {
    const unit = this.currentUnit();
    if (unit) {
      this.expireStatuses(unit);
      this.emit({ type: 'turnEnd', unit: unit.id });
    }
    this.current = null;
    this.nextActor();
  }

  expireStatuses(unit) {
    if (unit.wardRounds > 0) {
      unit.wardRounds -= 1;
      if (unit.wardRounds === 0) unit.ward = 0;
    }
    if (unit.markedRounds > 0) {
      unit.markedRounds -= 1;
      if (unit.markedRounds === 0) unit.marked = 0;
    }
    if (unit.rooted > 0) unit.rooted -= 1;
  }

  damageUnit(target, raw, { ignoreArmor = false, source = null } = {}) {
    if (target.health <= 0) return 0;
    let amount = raw;
    if (!ignoreArmor) {
      amount = Math.max(1, amount - target.armor - target.ward);
    }
    amount += target.marked;
    amount = Math.max(1, Math.min(amount, target.health));
    target.health -= amount;
    this.emit({ type: 'damage', unit: target.id, amount, source });
    this.log(`${target.name} takes ${amount} damage.`);
    if (target.health === 0) {
      this.emit({ type: 'death', unit: target.id });
      this.log(`${target.name} falls.`);
    }
    return amount;
  }

  healUnit(target, amount) {
    const healed = Math.max(0, Math.min(amount, target.maxHealth - target.health));
    if (healed === 0) return 0;
    target.health += healed;
    this.emit({ type: 'heal', unit: target.id, amount: healed });
    this.log(`${target.name} recovers ${healed} health.`);
    return healed;
  }

  resolveAttack(attacker, defender) {
    this.emit({ type: 'attack', attacker: attacker.id, target: defender.id, range: attacker.range });
    this.damageUnit(defender, attacker.damage, { source: attacker.id });
    if (
      defender.health > 0 &&
      !defender.retaliated &&
      hex.distance(attacker.hex, defender.hex) <= defender.range
    ) {
      defender.retaliated = true;
      const back = Math.max(1, Math.floor(defender.damage / 2));
      this.emit({ type: 'retaliate', attacker: defender.id, target: attacker.id, range: defender.range });
      this.damageUnit(attacker, back, { source: defender.id });
    }
    this.checkOutcome();
  }

  // ---------------------------------------------------------------- movement

  /** Map of hex key -> movement cost for a unit's remaining movement. */
  reachable(unit) {
    const costs = new Map([[hex.key(unit.hex), 0]]);
    if (unit.movementLeft <= 0) return costs;
    const queue = [unit.hex];
    for (let index = 0; index < queue.length; index += 1) {
      const current = queue[index];
      const cost = costs.get(hex.key(current));
      if (cost >= unit.movementLeft) continue;
      for (const next of hex.neighbors(current)) {
        const nextKey = hex.key(next);
        if (costs.has(nextKey) || this.occupied(next, unit.id)) continue;
        costs.set(nextKey, cost + 1);
        queue.push(next);
      }
    }
    costs.delete(hex.key(unit.hex));
    return costs;
  }

  reachableHexes(unit) {
    return [...this.reachable(unit).keys()].map(hex.fromKey);
  }

  attackTargets(unit) {
    if (unit.hasActed) return [];
    return this.livingUnits().filter(
      (target) =>
        target.team !== unit.team &&
        hex.distance(unit.hex, target.hex) <= unit.range,
    );
  }

  // ------------------------------------------------------------------- cards

  targetHexes(unit, card) {
    const rule = card.rule;
    if (rule.kind === 'self') return [];
    const result = [];
    if (rule.kind === 'enemy' || rule.kind === 'ally') {
      const team = rule.kind === 'enemy' ? 'other' : unit.team;
      for (const other of this.livingUnits()) {
        if (team === 'other' ? other.team === unit.team : other.team !== team) continue;
        const gap = hex.distance(unit.hex, other.hex);
        if (gap >= rule.min && gap <= rule.max) result.push({ ...other.hex });
      }
    } else if (rule.kind === 'empty') {
      for (const cell of hex.allHexes()) {
        const gap = hex.distance(unit.hex, cell);
        if (gap < Math.max(1, rule.min) || gap > rule.max) continue;
        if (this.occupied(cell)) continue;
        result.push(cell);
      }
    }
    return result;
  }

  cardTargets(handIndex) {
    const unit = this.currentUnit();
    if (!unit || unit.team !== 'allies') return [];
    const cardId = unit.hand[handIndex];
    if (!cardId) return [];
    return this.targetHexes(unit, cardById(cardId));
  }

  validateTarget(unit, card, targetHex) {
    const rule = card.rule;
    if (rule.kind === 'self') {
      if (targetHex) throw new BattleError('This card targets only its caster.');
      return;
    }
    if (!targetHex) throw new BattleError('Choose a target hex.');
    if (!hex.makeHex(targetHex.column, targetHex.row)) {
      throw new BattleError('That hex is outside the arena.');
    }
    const gap = hex.distance(unit.hex, targetHex);
    if (gap < rule.min || gap > rule.max) {
      throw new BattleError(
        `Target must be ${rule.min}–${rule.max} hexes away (it is ${gap}).`,
      );
    }
    if (rule.kind === 'empty') {
      if (this.unitAt(targetHex)) throw new BattleError('That hex is occupied.');
      return;
    }
    const target = this.unitAt(targetHex);
    if (!target) throw new BattleError('That hex is empty.');
    const wantAlly = rule.kind === 'ally';
    if ((target.team === unit.team) !== wantAlly) {
      throw new BattleError(wantAlly ? 'Choose an ally.' : 'Choose an enemy.');
    }
  }

  // --------------------------------------------------------------- commands

  receive(command) {
    if (this.outcome) throw new BattleError('The battle is already over.');
    if (!command || typeof command !== 'object') {
      throw new BattleError('Unknown command.');
    }
    const unit = command.unit === undefined ? this.currentUnit() : this.unit(command.unit);
    if (!unit || unit.id !== this.current) {
      throw new BattleError('It is not that unit’s turn.');
    }
    if (unit.team !== 'allies') throw new BattleError('The Torment acts on its own.');

    switch (command.type) {
      case 'move':
        return this.commandMove(unit, command.to);
      case 'attack':
        return this.commandAttack(unit, command.target);
      case 'playCard':
        return this.commandPlayCard(unit, command.handIndex, command.target ?? null);
      case 'endTurn':
        this.endTurn();
        return this.drainEvents();
      default:
        throw new BattleError('Unknown command.');
    }
  }

  commandMove(unit, to) {
    if (!hex.makeHex(to?.column, to?.row)) throw new BattleError('That hex is outside the arena.');
    if (unit.rooted > 0) throw new BattleError(`${unit.name} is rooted and cannot move.`);
    const costs = this.reachable(unit);
    const cost = costs.get(hex.key(to));
    if (cost === undefined) throw new BattleError('That hex is out of reach.');
    const from = { ...unit.hex };
    unit.hex = { ...to };
    unit.movementLeft -= cost;
    this.emit({ type: 'move', unit: unit.id, from, to: { ...to } });
    this.log(`${unit.name} moves ${cost} hex${cost === 1 ? '' : 'es'}.`);
    return this.drainEvents();
  }

  commandAttack(unit, targetId) {
    if (unit.hasActed) throw new BattleError(`${unit.name} has already acted.`);
    const target = this.unit(targetId);
    if (!target || target.health <= 0 || target.team === unit.team) {
      throw new BattleError('Choose a living enemy.');
    }
    if (hex.distance(unit.hex, target.hex) > unit.range) {
      throw new BattleError('That enemy is out of range.');
    }
    unit.hasActed = true;
    this.resolveAttack(unit, target);
    if (!this.outcome) this.endTurn();
    return this.drainEvents();
  }

  commandPlayCard(unit, handIndex, targetHex) {
    if (unit.hasActed) throw new BattleError(`${unit.name} has already acted.`);
    const cardId = unit.hand[handIndex];
    if (!cardId) throw new BattleError('No such card in hand.');
    const card = cardById(cardId);
    if (unit.fervor < card.cost) {
      throw new BattleError(`Not enough fervor for ${card.name}.`);
    }
    this.validateTarget(unit, card, targetHex);

    unit.hand.splice(handIndex, 1);
    unit.discard.push(cardId);
    unit.fervor -= card.cost;
    this.emit({ type: 'card', unit: unit.id, card: cardId, target: targetHex });
    this.log(`${unit.name} plays ${card.name}.`);

    this.applyCard(unit, card, targetHex);
    unit.hasActed = true;
    if (!this.outcome) this.endTurn();
    return this.drainEvents();
  }

  applyCard(unit, card, targetHex) {
    const primary = targetHex
      ? this.unitAt(targetHex)
      : card.rule.kind === 'self'
        ? unit
        : null;
    for (const effect of card.effects) {
      switch (effect.type) {
        case 'damage':
          if (primary) {
            this.damageUnit(primary, effect.amount, {
              ignoreArmor: effect.ignoreArmor,
              source: unit.id,
            });
          }
          break;
        case 'heal':
          if (primary) this.healUnit(primary, effect.amount);
          break;
        case 'ward':
          if (primary) {
            primary.ward = Math.max(primary.ward, effect.amount);
            primary.wardRounds = Math.max(primary.wardRounds, effect.rounds);
            this.emit({ type: 'status', unit: primary.id, status: 'ward' });
            this.log(`${primary.name} is warded.`);
          }
          break;
        case 'root':
          if (primary) {
            primary.rooted = Math.max(primary.rooted, effect.rounds);
            this.emit({ type: 'status', unit: primary.id, status: 'rooted' });
            this.log(`${primary.name} is rooted.`);
          }
          break;
        case 'poison':
          if (primary) {
            primary.poison = Math.max(primary.poison, effect.damage);
            primary.poisonRounds = Math.max(primary.poisonRounds, effect.rounds);
            this.emit({ type: 'status', unit: primary.id, status: 'poison' });
            this.log(`${primary.name} is poisoned.`);
          }
          break;
        case 'mark':
          if (primary) {
            primary.marked = Math.max(primary.marked, effect.bonus);
            primary.markedRounds = Math.max(primary.markedRounds, effect.rounds);
            this.emit({ type: 'status', unit: primary.id, status: 'marked' });
            this.log(`${primary.name} is marked.`);
          }
          break;
        case 'haste':
          if (primary) {
            if (primary.id === unit.id) primary.movementLeft += effect.movement;
            else primary.haste += effect.movement;
            this.emit({ type: 'status', unit: primary.id, status: 'haste' });
            this.log(`${primary.name} gains ${effect.movement} movement.`);
          }
          break;
        case 'blink': {
          if (!targetHex) break;
          const from = { ...unit.hex };
          unit.hex = { ...targetHex };
          this.emit({ type: 'move', unit: unit.id, from, to: { ...targetHex } });
          this.log(`${unit.name} steps through the veil.`);
          break;
        }
        case 'line': {
          if (!targetHex) break;
          const cells = hex.line(unit.hex, targetHex).slice(1);
          this.emit({ type: 'line', from: { ...unit.hex }, cells, color: 0x9fe8ff });
          for (const cell of cells) {
            const victim = this.unitAt(cell);
            if (victim && victim.team !== unit.team) {
              this.damageUnit(victim, effect.amount, {
                ignoreArmor: true,
                source: unit.id,
              });
            }
          }
          break;
        }
        case 'volley': {
          if (!targetHex) break;
          this.emit({ type: 'burst', hex: { ...targetHex }, radius: effect.radius });
          for (const victim of this.livingUnits()) {
            if (
              victim.team !== unit.team &&
              hex.distance(victim.hex, targetHex) <= effect.radius
            ) {
              this.damageUnit(victim, effect.amount, {
                ignoreArmor: false,
                source: unit.id,
              });
            }
          }
          break;
        }
        case 'assassinate': {
          if (!primary) break;
          const wounded = primary.health * 100 <= primary.maxHealth * effect.threshold;
          this.damageUnit(primary, wounded ? effect.wounded : effect.healthy, {
            ignoreArmor: false,
            source: unit.id,
          });
          break;
        }
        default:
          throw new BattleError(`Unknown card effect: ${effect.type}`);
      }
    }
    this.checkOutcome();
  }

  // ------------------------------------------------------------------ enemy

  /** Damage this unit can expect to deal after armour, wards, and marks. */
  expectedDamage(unit, target) {
    const mitigated = Math.max(1, unit.damage - target.armor - target.ward);
    return Math.max(1, mitigated + target.marked);
  }

  /** Blows this unit needs to break the target, at least one. */
  hitsToKill(unit, target) {
    return Math.ceil(target.health / this.expectedDamage(unit, target));
  }

  /**
   * Value of landing one hit on a heroine from a given cell. Wounded heroines
   * are worth finishing, dangerous ones are worth removing early, and tough or
   * warded ones are less attractive. A blow that would kill is decisive, while
   * a survivor's counter-attack counts against the trade.
   */
  enemyAttackScore(unit, target, from = unit.hex) {
    const damage = this.expectedDamage(unit, target);
    const gap = hex.distance(from, target.hex);
    const wounded = 1 - target.health / target.maxHealth;
    let score =
      wounded * ENEMY_TACTICS.wounded -
      this.hitsToKill(unit, target) * ENEMY_TACTICS.hitsToKill +
      target.damage * ENEMY_TACTICS.threatDamage +
      target.range * ENEMY_TACTICS.threatRange -
      target.armor * ENEMY_TACTICS.armor -
      target.ward * ENEMY_TACTICS.ward -
      gap * ENEMY_TACTICS.distance;
    if (damage >= target.health) {
      score += ENEMY_TACTICS.kill;
    } else if (gap <= target.range && !target.retaliated) {
      const back = Math.max(1, Math.floor(target.damage / 2) - unit.armor - unit.ward);
      score -= back * ENEMY_TACTICS.retaliation;
    }
    return score;
  }

  /**
   * How much an enemy wants to hunt a heroine from where it stands. A target it
   * can reach and strike this turn gets a large bonus, so an enemy never walks
   * past a hit it could take.
   */
  enemyTargetScore(unit, target, { from = unit.hex, inReach = false } = {}) {
    let score = this.enemyAttackScore(unit, target, from);
    if (inReach) score += ENEMY_TACTICS.reach;
    return score;
  }

  /** The heroine this enemy should hunt: the most valuable one it can reach. */
  chooseEnemyTarget(unit, costs) {
    const reach = [...costs.keys()].map(hex.fromKey);
    let best = null;
    let bestScore = -Infinity;
    for (const target of this.livingUnits('allies')) {
      const inReach =
        hex.distance(unit.hex, target.hex) <= unit.range ||
        reach.some((cell) => hex.distance(cell, target.hex) <= unit.range);
      const score = this.enemyTargetScore(unit, target, { inReach });
      if (score > bestScore || (score === bestScore && best && target.id < best.id)) {
        best = target;
        bestScore = score;
      }
    }
    return best;
  }

  /** Walking distance from a hex to every open hex, treating units but `exceptId` as walls. */
  distanceMap(start, exceptId = null) {
    const distances = new Map([[hex.key(start), 0]]);
    const queue = [start];
    for (let index = 0; index < queue.length; index += 1) {
      const current = queue[index];
      const distance = distances.get(hex.key(current));
      if (distance >= 20) continue;
      for (const next of hex.neighbors(current)) {
        const nextKey = hex.key(next);
        if (distances.has(nextKey) || this.occupied(next, exceptId)) continue;
        distances.set(nextKey, distance + 1);
        queue.push(next);
      }
    }
    return distances;
  }

  /**
   * Score one reachable cell. A cell that can strike a heroine is worth far
   * more than one that cannot; otherwise the cell is ranked by walking distance
   * toward the chosen target. The best victim is returned with the score so the
   * plan and the attack always agree.
   */
  enemyStepScore(unit, cell, cost, approach, approachMap, canWalk) {
    const allies = this.livingUnits('allies');
    // A ranged unit that backs into a melee heroine is not really retreating.
    const exposed =
      unit.range > 1
        ? allies.filter(
            (other) => other.range === 1 && hex.distance(cell, other.hex) === 1,
          ).length
        : 0;
    let victim = null;
    let hit = -Infinity;
    for (const ally of allies) {
      const gap = hex.distance(cell, ally.hex);
      if (gap > unit.range) continue;
      let value = this.enemyAttackScore(unit, ally, cell);
      if (unit.range > 1) {
        // Kite toward the far edge of the range instead of trading in melee.
        value -= Math.abs(gap - unit.range) * ENEMY_TACTICS.kite;
        value -= exposed * ENEMY_TACTICS.meleeExposure;
      }
      if (value > hit) {
        hit = value;
        victim = ally;
      }
    }
    if (victim) {
      return {
        score: ENEMY_TACTICS.attack + hit - cost * ENEMY_TACTICS.moveCost,
        victim,
      };
    }

    if (canWalk) {
      const walk = approachMap.get(hex.key(cell));
      // Do not step into a pocket the target cannot be reached from while a
      // real path exists; standing still is better than oscillating in a dead
      // end.
      if (walk === undefined) return { score: -Infinity, victim: null };
      return {
        score: -walk * ENEMY_TACTICS.approach - cost * ENEMY_TACTICS.moveCost,
        victim: null,
      };
    }
    return {
      score: -hex.distance(cell, approach.hex) * ENEMY_TACTICS.approach -
        cost * ENEMY_TACTICS.moveCost,
      victim: null,
    };
  }

  /**
   * Pick the best cell this enemy can reach and the heroine it should hit from
   * there. Ranged attackers prefer the far edge of their range, melee units
   * close along a walkable path, and a small hysteresis keeps an enemy from
   * shuffling between cells that are effectively equivalent.
   */
  chooseEnemyStep(unit, costs) {
    const approach = this.chooseEnemyTarget(unit, costs);
    const stay = { cell: { ...unit.hex }, cost: 0 };
    if (!approach) return { ...stay, victim: null };

    const approachMap = this.distanceMap(approach.hex, unit.id);
    const canWalk = approachMap.has(hex.key(unit.hex));
    const stayScore = this.enemyStepScore(unit, stay.cell, 0, approach, approachMap, canWalk);
    let best = { ...stay, ...stayScore };
    for (const [key, cost] of costs) {
      const cell = hex.fromKey(key);
      if (hex.sameHex(cell, unit.hex)) continue;
      const scored = this.enemyStepScore(unit, cell, cost, approach, approachMap, canWalk);
      if (scored.score > best.score) best = { cell, cost, ...scored };
    }

    if (best.cost > 0 && best.score - stayScore.score <= ENEMY_TACTICS.hysteresis) {
      return { ...stay, ...stayScore };
    }
    return best;
  }

  runEnemyTurn() {
    if (this.outcome) return [];
    const unit = this.currentUnit();
    if (!unit || unit.team === 'allies') return [];

    const costs = this.reachable(unit);
    const step = this.chooseEnemyStep(unit, costs);
    if (step.cost > 0) {
      const from = { ...unit.hex };
      unit.hex = { ...step.cell };
      unit.movementLeft -= step.cost;
      this.emit({ type: 'move', unit: unit.id, from, to: { ...unit.hex } });
      this.log(`${unit.name} takes position.`);
    }
    if (step.victim) {
      unit.hasActed = true;
      this.resolveAttack(unit, step.victim);
    }
    if (!this.outcome) this.endTurn();
    return this.drainEvents();
  }

  // --------------------------------------------------------------- snapshot

  snapshot() {
    const current = this.currentUnit();
    const player = current && current.team === 'allies' ? current : null;
    const reachable = player && !player.hasActed ? this.reachableHexes(player) : [];
    const attackable = player ? this.attackTargets(player).map((unit) => unit.id) : [];
    const hand = player
      ? player.hand.map((cardId, index) => {
          const card = cardById(cardId);
          const targets = this.targetHexes(player, card);
          return {
            index,
            id: card.id,
            name: card.name,
            cost: card.cost,
            text: card.text,
            icon: card.icon,
            playable:
              player.fervor >= card.cost &&
              (card.rule.kind === 'self' || targets.length > 0),
            needsTarget: card.rule.kind !== 'self',
          };
        })
      : [];

    return {
      encounter: this.encounter,
      name: this.encounterName,
      round: this.round,
      version: this.version,
      outcome: this.outcome,
      current: this.current,
      currentName: current?.name ?? null,
      isPlayerTurn: this.isPlayerTurn(),
      turnOrder: this.order.map((id) => {
        const unit = this.unit(id);
        return unit
          ? {
              id,
              name: unit.name,
              character: unit.character,
              team: unit.team,
              health: unit.health,
              maxHealth: unit.maxHealth,
              initiative: unit.initiative,
            }
          : null;
      }).filter(Boolean),
      units: this.units.map((unit) => ({
        id: unit.id,
        character: unit.character,
        name: unit.name,
        title: unit.title,
        team: unit.team,
        color: unit.color,
        shape: unit.shape,
        hex: { ...unit.hex },
        health: unit.health,
        maxHealth: unit.maxHealth,
        damage: unit.damage,
        armor: unit.armor,
        initiative: unit.initiative,
        movement: unit.movement,
        range: unit.range,
        ward: unit.ward,
        wardRounds: unit.wardRounds,
        poison: unit.poison,
        poisonRounds: unit.poisonRounds,
        marked: unit.marked,
        markedRounds: unit.markedRounds,
        rooted: unit.rooted,
        movementLeft: unit.movementLeft,
        hasActed: unit.hasActed,
        fervor: unit.fervor,
        handSize: unit.hand.length,
        deckSize: unit.deck.length,
      })),
      hand,
      fervor: player?.fervor ?? 0,
      maxFervor: FERVOR_MAX,
      movementLeft: player?.movementLeft ?? 0,
      reachable,
      attackable,
      log: this.logLines.slice(-9),
    };
  }
}

/** Convenience factory used by tests and the session. */
export function createBattle(spec, seed = 1) {
  return new Battle(spec, seed);
}
