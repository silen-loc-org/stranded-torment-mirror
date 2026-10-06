## Torment

All female characters, against torment.



### Characters

- Aislinn -> Witch - born from a dream of a Mermaid
- Finella -> Assassin - started by killing a King
- Atlanta -> Hunteress - grew in fame by bow and arrow
- 



### Teams

- Full control over four characters.
- Player per character.


### Gameplay
- Turn-based gameplay
- As long as the round is won, all characters are alive again.
- Attacks buttons look like tarrot cards
- Players can buy items in the shop in between rounds.

## Playable prototype: Aislinn's Trial

The current prototype is a small, runnable turn-based tactics game with one playable character, Aislinn (a green blob), and two red-blob enemies. It uses a 14×12 tile arena with walls, a perspective-squashed top-down view, line-of-sight ranged combat, a melee pursuer, and a telegraphed ranged enemy.

### Build and run

1. Install a Rust toolchain and the system libraries required by Macroquad for your platform.
2. From the repository root, run `cargo run` (or `cargo run --release` for an optimized build).
3. The Rust modules are compiled from `src/main.rs`: `grid.rs` supplies the map, Bresenham line of sight, and BFS; `entities.rs` defines attacks and combatants; `turns.rs` advances the turn state machine; and `render.rs` handles projection and drawing.

### Controls

- **Dash skill (Chariot icon):** Click the skill or Aislinn, then hover over and click a highlighted floor tile to dash up to three walkable tiles. The shortest route is previewed on the board. Each successful dash gives the enemies their turn.
- **Spell skill (Magician icon):** Click the skill, then click a red enemy on a valid green tile. Green tiles are within spell range and line of sight; red tiles are blocked or out of range. Damage is applied immediately and a short arcing projectile visual plays.
- **End Turn:** Click the button to end Aislinn's turn early. `R` and `Space` remain available as keyboard shortcuts for spell targeting and ending the turn.

The ranged spell has range 5 and deals 3 damage; it recharges at the end of each round. Enemies take turns in sequence, and their cooldowns tick at round end. The ranged enemy draws a warning line for one turn before firing, giving Aislinn a chance to move behind a wall. Aislinn recovers 1 HP at each round end.

The board is projected as horizontal tile rows with vertical spacing squashed to 55%. Rows farther up the board are progressively scaled down, and their spacing is accumulated using the neighboring row scales to avoid gaps. Tile picking reverses this projection by hit-testing each projected tile, which keeps mouse targeting aligned with what is drawn.
