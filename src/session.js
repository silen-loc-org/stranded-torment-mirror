// Session flow: title -> new game (choose a heroine) -> village -> battle ->
// result -> village. The village holds the market (buy cards with gold) and the
// hall (recruit heroines with honor). Saves capture the village or a battle in
// progress. Keeps the headless engine reusable from tests and the Three.js view.

import { Battle } from './battle.js';
import { CHARACTERS, ENCOUNTERS, battleSpec } from './catalog.js';
import { SAVE_VERSION } from './saves.js';
import {
  applyRewards,
  buyCard,
  createProfile,
  recruit,
  rewardsFor,
  validateProfile,
} from './profile.js';

export class Session {
  constructor(seed = 0x5eed) {
    this.screen = 'title';
    this.profile = null;
    this.encounterIndex = 0;
    this.battle = null;
    this.outcome = null;
    this.rewards = null;
    this.seed = Number(seed) >>> 0;
    this.serial = 0;
    // Bumped on every change so the DOM knows when to redraw, even when the
    // battle itself has not changed (buying a card, recruiting).
    this.revision = 0;
  }

  newGame(starter) {
    this.profile = createProfile(starter);
    this.battle = null;
    this.outcome = null;
    this.rewards = null;
    this.encounterIndex = 0;
    this.screen = 'village';
    this.serial += 1;
  }

  start(index = this.encounterIndex) {
    if (!this.profile) throw new Error('Start a new game first.');
    if (!Number.isInteger(index) || index < 0 || index >= ENCOUNTERS.length) {
      throw new Error('That encounter does not exist.');
    }
    this.encounterIndex = index;
    this.seed = (Math.imul(this.seed, 1664525) + 1013904223) >>> 0;
    this.battle = new Battle(battleSpec(index, this.party()), this.seed);
    this.screen = 'battle';
    this.outcome = null;
    this.rewards = null;
    this.serial += 1;
  }

  /** The heroines going into a battle, with the cards each one owns. */
  party() {
    return this.profile.party.map((character) => ({
      character,
      cards: [...this.profile.cards[character]],
    }));
  }

  settle() {
    if (!this.battle || !this.battle.outcome || this.screen !== 'battle') return;
    const kills = this.battle.units.filter(
      (unit) => unit.team === 'torment' && unit.health <= 0,
    ).length;
    this.outcome = this.battle.outcome;
    this.rewards = rewardsFor(kills, this.outcome);
    applyRewards(this.profile, this.rewards);
    this.screen = 'result';
  }

  receive(command) {
    if (!command || typeof command !== 'object') throw new Error('Unknown command.');
    this.revision += 1;
    switch (command.type) {
      case 'newGame':
        this.newGame(command.starter);
        return [];
      case 'start':
        this.start(command.index);
        return [];
      case 'retry':
        this.start(this.encounterIndex);
        return [];
      case 'village':
        // Leaving a battle in progress forfeits its rewards; a finished battle
        // has already paid out.
        this.screen = 'village';
        this.battle = null;
        this.outcome = null;
        this.rewards = null;
        return [];
      case 'title':
        this.screen = 'title';
        this.battle = null;
        this.outcome = null;
        this.rewards = null;
        return [];
      case 'recruit':
        this.requireProfile();
        recruit(this.profile, command.heroine);
        return [];
      case 'buy':
        this.requireProfile();
        buyCard(this.profile, command.card);
        return [];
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

  requireProfile() {
    if (!this.profile) throw new Error('Start a new game first.');
  }

  needsEnemyTurn() {
    return this.screen === 'battle' && Boolean(this.battle?.needsEnemyTurn());
  }

  enemyAct() {
    if (!this.needsEnemyTurn()) return [];
    this.revision += 1;
    const events = this.battle.runEnemyTurn();
    this.settle();
    return events;
  }

  drainEvents() {
    return this.battle ? this.battle.drainEvents() : [];
  }

  /** Only the village and a battle in progress can be saved. */
  canSave() {
    return this.profile !== null && (this.screen === 'village' || this.screen === 'battle');
  }

  /** The JSON-safe state a save slot stores. */
  serialize() {
    if (!this.canSave()) throw new Error('The game can only be saved in the village or a battle.');
    return {
      version: SAVE_VERSION,
      screen: this.screen,
      seed: this.seed,
      profile: structuredClone(this.profile),
      encounterIndex: this.encounterIndex,
      battle: this.battle ? this.battle.toState() : null,
    };
  }

  /** Short description of the current state, shown on the save slot. */
  saveLabel() {
    const names = this.profile.party.map((id) => CHARACTERS[id].name).join(', ');
    return {
      where:
        this.screen === 'battle'
          ? ENCOUNTERS[this.encounterIndex].name
          : 'The village',
      party: names,
      honor: this.profile.honor,
      gold: this.profile.gold,
    };
  }

  /** Replace the current game with a saved one. Throws if the save is unusable. */
  load(state) {
    if (!state || state.version !== SAVE_VERSION) {
      throw new Error('This save was made by a different version of the game.');
    }
    const profile = validateProfile(structuredClone(state.profile));
    const battle = state.battle ? Battle.fromState(state.battle) : null;
    if (state.screen === 'battle' && (!battle || battle.outcome)) {
      throw new Error('The saved battle is damaged.');
    }
    if (!ENCOUNTERS[state.encounterIndex]) throw new Error('The saved battle is damaged.');

    this.profile = profile;
    this.seed = Number(state.seed) >>> 0;
    this.encounterIndex = state.encounterIndex;
    this.battle = state.screen === 'battle' ? battle : null;
    this.outcome = null;
    this.rewards = null;
    this.screen = this.battle ? 'battle' : 'village';
    // A new serial tells the view to rebuild the units it was showing.
    this.serial += 1;
    this.revision += 1;
  }

  snapshot() {
    return {
      screen: this.screen,
      revision: this.revision,
      serial: this.serial,
      profile: this.profile,
      encounterIndex: this.encounterIndex,
      outcome: this.outcome,
      rewards: this.rewards,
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
