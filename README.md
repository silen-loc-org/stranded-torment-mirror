# Torment

Female heroines stand together against the Torment, a dark force embodying misogyny and hatred of women.

### Characters

- Aislinn -> Witch - born from a dream of a Mermaid
- Finella -> Assassin - started by killing a King
- Atlanta -> Hunteress - grew in fame by bow and arrow

## Playable prototype

Choose Aislinn and a placeholder goddess, enter the dungeon from a 3D Town, arrange your team on friendly hexes, then start automatic combat against dark Silencers and Spitebound. Combat runs at 30 ticks/second with continuous movement, target acquisition, melee attacks, cooldowns, body separation/lateral steering, and ranged projectiles that deal damage on impact. Every victory, defeat, or draw returns to Town and awards 5 Wrath per kill plus 25 for a victory.

Fight and Town engines are independent of Bevy; a coordinator routes their events and storage transitions. The native view uses actual 3D meshes, lighting, and a tilted camera for both Town and the dungeon. Unit positions, health bars, projectiles, and fight results are derived from engine snapshots.

The Town shop sells persistent equipment. Two items can be equipped to Aislinn, with no duplicate equipped item types. Victory unlocks the next of three dungeon levels; unlocked levels can be replayed. Losing does not remove Wrath, owned/equipped items, the chosen goddess, or previous unlocks. Fallen heroines recover before the next fight.

The **AI combat test** temporarily adds melee Finella and ranged Atlanta alongside Aislinn against two melee and two ranged enemies. It uses the same fight engine, but awards no Wrath and never changes the saved campaign.

**Prototype limits:** character/building models are procedural placeholders, Town uses a fixed clickable camera rather than free roaming, and there are three encounters and one local campaign slot. Goddess blessings, Aislinn's named abilities/Bran companion, recruitment, and mid-fight resume are not implemented. Visual appearance and UI interactions have not been tested; all behavioral verification is headless.

### Build and run

Use Rust 1.99 (configured in `mise.toml`), a graphical desktop, and a Vulkan-capable graphics driver. The native window supports Linux X11 and Wayland.

```sh
cargo run
```

The first native build compiles Bevy and can take time. No downloaded character models or external art files are required.

### Controls

Buttons expose the same commands as these keyboard shortcuts:

Scroll the left panel to reach controls and equipment below the fold.

- **1 / 2 / 3:** choose Aislinn with placeholder Goddess I / II / III and begin in Town.
- **Town:** click the left shop building or right dungeon entrance. Buttons select any unlocked level; **D** enters the highest unlocked level.
- **S:** open the shop; **Esc** closes it and dismisses any result. Buy, Equip, and Unequip are separately saved transactions.
- **Mouse during placement:** select a bench ally with her button (or click a deployed ally), then click a friendly hex to deploy/reposition her. Bench buttons remove units; occupied/enemy-side hexes are rejected.
- **P:** quick-deploy the normal heroine or all three test allies to default friendly hexes.
- **Space:** start automatic combat. The camera stays fixed from placement through fighting; you cannot issue combat orders.
- **Esc during placement:** cancel and return to Town. Active combat cannot be abandoned.
- **T in Town:** enter the isolated AI combat test. **Esc** can exit test mode at any time.
- **R:** retry a failed save, or recover an available backup on the recovery screen.

Unresolved fights end in a draw after 180 simulated seconds. Simultaneous elimination is also a draw. Only victory grants its bonus and unlocks the next level.

### Shop

| Item | Cost | Bonus |
| --- | ---: | --- |
| Mistbound Charm | 20 Wrath | +25 health |
| Wrathglass Focus | 30 Wrath | +4 attack damage |
| Wayfarer's Wrap | 25 Wrath | +0.3 movement speed |

Items must be owned and assigned to a female campaign-roster member. Test allies are not permanent roster members and cannot receive campaign items.

### Saves and recovery

- The Linux save is `$XDG_DATA_HOME/torment/campaign.json`, falling back to `$HOME/.local/share/torment/campaign.json`. Relative/empty XDG paths fall back to HOME.
- Initial choices, dungeon battle-ID reservations, every completed fight, and purchases/equipment changes are saved automatically before state is committed. Closing during combat loads the prior campaign checkpoint in Town; current combat and mid-fight kills are not saved.
- Writes use a synced temporary file and atomic rename. `campaign.json.bak` retains the preceding valid checkpoint. Only one process can own the campaign directory at a time.
- A failed save blocks further state changes and preserves the previously committed state. Fix the storage problem and press **R**; retry cannot double-award rewards or double-charge purchases. Pending unsaved changes remain in memory and are lost if you quit before a successful retry.
- Corrupt, unknown-content, or unsupported-version saves are never silently overwritten. The recovery screen offers a valid backup if available, or explicit start-over confirmation. Recovery may roll back one checkpoint. Confirming start over does not overwrite until you choose and successfully save a new heroine/goddess.
- Persistence handles ordinary interrupted writes, not a guarantee against every power-loss/filesystem failure. There are no cloud services, accounts, or secrets.

### Code boundaries

- `src/fight/`: pure placement/combat engine, receiving commands and emitting events/snapshots.
- `src/town.rs`: pure campaign/shop/equipment/reward engine with staged transitions.
- `src/persistence.rs`: versioned filesystem and in-memory storage adapters.
- `src/app.rs`: event routing, save-before-commit, recovery, and simulation clock.
- `src/view/`: native Bevy rendering/input only. Bevy entity IDs and presentation timers never enter engine rules.

### Verification without a window

```sh
cargo test --no-default-features
cargo check --all-targets
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --no-default-features --all-targets -- -D warnings
```

Behavioral tests call the engines and coordinator directly, with in-memory/failure-injecting stores and isolated filesystem directories. They include 20 real win/loss/disk-restart cycles preserving choices, Wrath, equipment, and progression. No tests initialize Bevy or drive the UI. `mise run test` uses the same headless feature selection with Nextest.
