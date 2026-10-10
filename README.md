## Torment

All female characters, against torment.



### Characters

- Aislinn -> Witch - born from a dream of a Mermaid
- Finella -> Assassin - started by killing a King
- Atlanta -> Hunteress - grew in fame by bow and arrow
- 



### Gameplay
- Arrange your team before starting each fight.
- Once combat starts, characters move and attack automatically.
- The team that loses its last unit loses the fight.
- The shop and next-level flow are currently simple prototype stubs.

## Playable prototype: The Trial Grounds

The current prototype is a small, runnable auto-battler with Aislinn and Finella against two simple enemies. It uses a 14×12 open arena divided into setup sides and a perspective-squashed top-down view. Character visuals remain procedural; no character art assets are required.

### Build and run

1. Install a Rust toolchain and the system libraries required by Macroquad for your platform.
2. From the repository root, run `cargo run` (or `cargo run --release` for an optimized build). With mise installed, use `mise watch run` to automatically rerun the game when Rust source or Cargo files change.
3. The Rust modules are compiled from `src/main.rs`: `grid.rs` supplies the arena and pathfinding; `entities.rs` defines combatants and attacks; `game.rs` runs setup and automatic combat; and `render.rs` handles projection and drawing.

### Controls

- **Setup:** Aislinn and Finella start on the bench. Click a bench character, then click an empty tile on your side to deploy her. Click a deployed character and an empty tile to reposition her.
- **Start Battle:** Click **Start Battle**. Both teams move and attack automatically until one side has no living units.
- **Shop:** Open the separate shop screen from setup or after a fight; it currently says **Coming soon**. Press **Back** or `Esc` to return.
- **Next Level:** After a result, click **Next Level** to replay the same scenario with fresh units.

The board is projected as horizontal tile rows with vertical spacing squashed to 55%. Rows farther up the board are progressively scaled down, and their spacing is accumulated using the neighboring row scales to avoid gaps. Tile picking reverses this projection by hit-testing each projected tile, which keeps mouse targeting aligned with what is drawn.
