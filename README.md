# Torment

A turn-based hex tactics battle with ability cards, rendered with Three.js.

Three heroines — Aislinn the Dreamweaver, Finella the Assassin, and Atlanta the
Huntress — stand against the Torment. Fights borrow the shape of a Heroes of
Might & Magic battlefield rather than an auto-battler: units act in initiative
order, movement and attacks share a turn, and each heroine's abilities are cards
drawn from her own deck.

## Run it

Requires Bun 1.4+ (pinned in `mise.toml`; run `mise install` first). There is no
build step — Bun only serves the files and runs the tests:

```sh
mise run dev
```

The dev host and port live in `mise.toml` under `[env]`:

```toml
[env]
HOST = "127.0.0.1"
PORT = "8080"
```

Open <http://127.0.0.1:8080> (or `http://localhost:8080`). Change `PORT` there if
the port is taken. Three.js is vendored under `vendor/`, so the game does not
download anything at runtime. All art comes from the bundled `assets/`
folder. The browser runs the same ES modules that Bun checks; nothing is bundled
for play.

## Bundle for deployment

```sh
bun run bundle
bun run serve:dist
```

`serve:dist` also honours `HOST` and `PORT` from the mise environment when run
through `mise exec`; it defaults to `127.0.0.1:8080`.

`bun run bundle` writes a deployable `dist/`:

- `app.js` — one minified ES module with Three.js, GLTFLoader, and the game
- `index.html` — rewritten with no import map, pointing at `app.js`
- `styles.css`
- `assets/` — only the models, textures, portraits, and card icons the game uses

The folder is self-contained; serve it from any static host. `dist/` is
gitignored and can be rebuilt at any time.

## How a fight works

- **Initiative.** Every living unit acts once per round, ordered by initiative
  (Finella 10, Atlanta 8, Aislinn 7, Silencer 6, Spitebound 5, Sorrowbrute 4).
  The turn strip at the top shows the current order.
- **Movement.** A heroine may move up to her movement value in hexes. Green
  hexes are reachable; moving does not end the turn. Units block each other.
- **One action.** After moving, a heroine may either make a basic attack or play
  an ability card. Attacking or playing a card ends her turn.
- **Range.** Basic attacks use the heroine's range in hexes (melee 1, Aislinn 3,
  Atlanta 4). Enemies in range are highlighted in red.
- **Retaliation.** A defender that survives a melee or ranged attack strikes
  back once per round for half its damage, if the attacker is within the
  defender's range.
- **Fervor and cards.** Each heroine starts a battle with 2 fervor and gains 2 at
  the start of each of her turns (maximum 6). She draws three cards at the start
  and one more each turn; played cards go to a discard pile that reshuffles when
  the deck runs out. Cards cost 1–3 fervor.
- **Winning.** Break every Torment unit to win. If every heroine falls the
  encounter is lost. A battle that lasts 20 rounds is a draw.

Damage is reduced by armour and by wards; Hunter's Mark adds bonus damage after
mitigation; poison ignores armour. Cards can also root, haste, heal, teleport,
pierce a line of enemies, or splash around a target.

## Heroines and cards

Every heroine owns a fixed five-card deck; the draw order is seeded per battle.

| Heroine | Role | Signature cards |
| --- | --- | --- |
| **Aislinn** | Ranged support, range 3 | Mist Lance, Veil of Bran, Dream Snare, Wind Tales, Lullaby |
| **Finella** | Melee assassin, movement 4 | Crooked Blade, Step Between, Venom Kiss, Widow's Due, Blood for Blood |
| **Atlanta** | Ranged hunter, range 4 | Piercing Shot, Hunter's Mark, Snare, Volley, Golden Stag |

## Encounters

1. **They Would Silence You** — two Torment scouts.
2. **Their Hatred Takes Form** — two footmen, two archers, and a Sorrowbrute.
3. **We Will Not Submit** — two Sorrowbrutes, a Silencer, and two Spitebound.

Encounters unlock in order for the session. Winning one unlocks the next; defeat
or a draw unlocks nothing. There is no save file yet, so progression lasts until
the page is reloaded.

## Controls

| Input | Action |
| --- | --- |
| Click a green hex | Move the active heroine |
| Click a red hex | Basic attack that enemy |
| Click a card, then a highlighted hex | Play a targeted ability |
| Click a self-only card | Play it immediately |
| `1`–`6` | Pick a card from hand |
| `Space` | End turn (or advance from the result screen) |
| `Esc` / right-click | Cancel aiming |
| `R` on the result screen | Retry the encounter |

## Layout

```
index.html          screen shell and import map
styles.css          overlay UI styling
src/hex.js          hex-grid math (odd-row offset, distance, lines)
src/catalog.js      heroines, enemies, cards, encounters
src/battle.js       headless turn-based rules engine and enemy AI
src/session.js      menu → battle → result flow
src/view.js         Three.js battlefield, units, highlights, effects
src/main.js         DOM UI, input, and the animation loop
src/assets.js       asset paths shared by the view and the bundler
scripts/serve.js    Bun static file server
scripts/check.js    Bun build check for every browser module
scripts/bundle.js   produces the deployable dist/ bundle
tests/              Bun tests for the grid and rules engine
vendor/             pinned Three.js module and GLTFLoader addons
assets/             castle kit, textures, and game icons
heros/              character notes and a story page per heroine
dist/               generated by `bun run bundle`
```

The rules engine has no renderer dependencies; `bun test` exercises it
headlessly.

## Verification

```sh
bun test
bun run check
```

The tests cover initiative order, movement blocking, attacks and retaliation,
every card effect, deck reshuffling, victory/defeat, enemy pathing, and session
progression.

## Assets

- Modular castle objects and textures from the bundled `assets/castle_objects`
  kit (walls, towers, gate, trees, props).
- Fantasy ground textures from `assets/textures_fantasy`.
- Card and portrait icons from `assets/game_icons` (game-icons.net).
- Three.js r187 is vendored under `vendor/` (MIT; see
  `vendor/THREE-LICENSE.txt`).

## Prototype limits

Characters are still procedural silhouettes rather than authored models, and
there is no campaign persistence, town economy, or equipment. The old Rust /
Bevy game code and its save format were removed; the repository now contains this
web game plus the original asset library and character notes.
