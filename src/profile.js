// The player's campaign record: who is in the party, which cards each heroine
// owns, and the two currencies. Plain data only, so it saves as JSON.
//
// Honor is earned per Torment unit killed and spent recruiting heroines. Gold is
// earned per kill and per victory and spent on cards in the village market.

import { CARDS, HEROINE_IDS, RECRUIT_HONOR, STARTING_CARDS, cardById, cardPrice } from './catalog.js';

export const HONOR_PER_KILL = 10;
export const GOLD_PER_KILL = 10;
export const GOLD_PER_VICTORY = 30;

export function createProfile(starter) {
  if (!HEROINE_IDS.includes(starter)) throw new Error('Choose one of the three heroines.');
  return {
    party: [starter],
    cards: { [starter]: [...STARTING_CARDS[starter]] },
    honor: 0,
    gold: 0,
  };
}

/** Throws a player-facing error if the saved profile cannot be used. */
export function validateProfile(profile) {
  if (!profile || !Array.isArray(profile.party) || profile.party.length === 0) {
    throw new Error('The saved campaign is damaged.');
  }
  for (const id of profile.party) {
    if (!HEROINE_IDS.includes(id) || !Array.isArray(profile.cards?.[id])) {
      throw new Error('The saved campaign is damaged.');
    }
    for (const cardId of profile.cards[id]) cardById(cardId);
  }
  if (!Number.isInteger(profile.honor) || !Number.isInteger(profile.gold)) {
    throw new Error('The saved campaign is damaged.');
  }
  return profile;
}

export function recruitCost(id) {
  return RECRUIT_HONOR[id];
}

export function recruit(profile, id) {
  if (!HEROINE_IDS.includes(id)) throw new Error('No such heroine.');
  if (profile.party.includes(id)) throw new Error(`${id} already fights with you.`);
  if (profile.party.length >= 3) throw new Error('The party is already full.');
  const cost = recruitCost(id);
  if (profile.honor < cost) throw new Error(`Recruiting costs ${cost} honor.`);
  profile.honor -= cost;
  profile.party.push(id);
  profile.cards[id] = [...STARTING_CARDS[id]];
}

export function buyCard(profile, cardId) {
  const card = cardById(cardId);
  if (!profile.party.includes(card.heroine)) {
    throw new Error(`Recruit ${card.heroine} before buying her cards.`);
  }
  if (profile.cards[card.heroine].includes(cardId)) throw new Error(`${card.name} is already owned.`);
  const price = cardPrice(card);
  if (profile.gold < price) throw new Error(`${card.name} costs ${price} gold.`);
  profile.gold -= price;
  profile.cards[card.heroine].push(cardId);
}

/** Cards the market sells: every card of a recruited heroine that she does not own. */
export function marketCards(profile) {
  return CARDS.filter(
    (card) =>
      profile.party.includes(card.heroine) && !profile.cards[card.heroine].includes(card.id),
  );
}

/** What a finished battle pays out. Kills pay even in defeat. */
export function rewardsFor(kills, outcome) {
  const victory = outcome === 'victory';
  return {
    victory,
    kills,
    honor: kills * HONOR_PER_KILL,
    gold: kills * GOLD_PER_KILL + (victory ? GOLD_PER_VICTORY : 0),
  };
}

export function applyRewards(profile, rewards) {
  profile.honor += rewards.honor;
  profile.gold += rewards.gold;
}
