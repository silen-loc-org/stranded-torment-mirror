// Save slots kept in localStorage. Each slot holds one JSON document: a small
// label for the slot list, and the session state needed to resume play.

export const SAVE_SLOTS = 3;
export const SAVE_VERSION = 1;

const KEY_PREFIX = 'torment.save.';

function storage() {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** The stored record for a slot, or null when it is empty or unreadable. */
export function readSlot(slot) {
  const store = storage();
  if (!store) return null;
  let raw = null;
  try {
    raw = store.getItem(KEY_PREFIX + slot);
  } catch {
    return null;
  }
  if (!raw) return null;
  try {
    const record = JSON.parse(raw);
    if (record?.version !== SAVE_VERSION || !record.state || !record.label) return null;
    return record;
  } catch {
    return null;
  }
}

export function writeSlot(slot, state, label) {
  const store = storage();
  if (!store) throw new Error('Saving needs browser storage, which is turned off.');
  const record = {
    version: SAVE_VERSION,
    savedAt: new Date().toISOString(),
    label,
    state,
  };
  try {
    store.setItem(KEY_PREFIX + slot, JSON.stringify(record));
  } catch {
    throw new Error('The game could not write the save. Browser storage may be full.');
  }
  return record;
}
