// Session flow: menu -> battle -> result -> next battle.
// Keeps the headless engine reusable from tests and the Three.js view.

import { Battle } from './battle.js';
import { ENCOUNTERS, battleSpec } from './catalog.js';

export class Session {
  constructor(seed = 0x5eed) {
    this.screen = 'menu';
    this.unlocked = 1;
    this.encounterIndex = 0;
    this.battle = null;
    this.outcome = null;
    this.seed = Number(seed) >>> 0;
    this.serial = 0;
    this.results = [];
  }

  start(index) {
    if (!Number.isInteger(index) || index < 0 || index >= ENCOUNTERS.length) {
      throw new Error('That encounter does not exist.');
    }
    if (index >= this.unlocked) {
      throw new Error('That encounter is still sealed.');
    }
    this.encounterIndex = index;
    this.seed = (Math.imul(this.seed, 1664525) + 1013904223) >>> 0;
    this.battle = new Battle(battleSpec(index), this.seed);
    this.screen = 'battle';
    this.outcome = null;
    this.serial += 1;
  }

  settle() {
    if (!this.battle || !this.battle.outcome || this.screen !== 'battle') return;
    this.outcome = this.battle.outcome;
    this.screen = 'result';
    this.results.push({
      encounter: this.encounterIndex,
      name: ENCOUNTERS[this.encounterIndex].name,
      outcome: this.outcome,
      round: this.battle.round,
    });
    if (this.outcome === 'victory') {
      this.unlocked = Math.min(
        ENCOUNTERS.length,
        Math.max(this.unlocked, this.encounterIndex + 2),
      );
    }
  }

  receive(command) {
    if (!command || typeof command !== 'object') throw new Error('Unknown command.');
    switch (command.type) {
      case 'start':
        this.start(command.index);
        return [];
      case 'retry':
        this.start(this.encounterIndex);
        return [];
      case 'menu':
        this.screen = 'menu';
        this.battle = null;
        this.outcome = null;
        this.encounterIndex = 0;
        return [];
      case 'continue': {
        const won = this.outcome === 'victory';
        const nextIndex = this.encounterIndex + 1;
        if (won && nextIndex < this.unlocked) {
          this.start(nextIndex);
        } else {
          this.screen = 'menu';
          this.battle = null;
          this.outcome = null;
        }
        return [];
      }
      case 'battle': {
        if (this.screen !== 'battle' || !this.battle) {
          throw new Error('No battle is in progress.');
        }
        const events = this.battle.receive(command.command);
        this.settle();
        return events;
      }
      default:
        throw new Error('Unknown command.');
    }
  }

  needsEnemyTurn() {
    return this.screen === 'battle' && Boolean(this.battle?.needsEnemyTurn());
  }

  enemyAct() {
    if (!this.needsEnemyTurn()) return [];
    const events = this.battle.runEnemyTurn();
    this.settle();
    return events;
  }

  drainEvents() {
    return this.battle ? this.battle.drainEvents() : [];
  }

  snapshot() {
    return {
      screen: this.screen,
      unlocked: this.unlocked,
      encounterIndex: this.encounterIndex,
      outcome: this.outcome,
      serial: this.serial,
      results: this.results.map((result) => ({ ...result })),
      encounters: ENCOUNTERS.map((encounter) => ({
        index: encounter.index,
        name: encounter.name,
        approach: encounter.approach,
        subtitle: encounter.subtitle,
        enemies: encounter.enemies.length,
      })),
      battle: this.battle ? this.battle.snapshot() : null,
    };
  }
}
