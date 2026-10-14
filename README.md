# Torment

Female heroines stand together against the Torment, a dark force embodying misogyny and hatred of women. The game is a persistent fantasy auto-battler prototype: choose a heroine, build a company in Town, arrange the party, then watch an automatic fight on a tilted 3D battlefield.

## Campaign

At the beginning, choose one starting heroine and a placeholder goddess:

- **Aislinn** — ranged
- **Finella** — melee
- **Atlanta** — ranged

Your chosen heroine is the only member of the initial campaign roster. Recruit the other heroines at Town's Recruitment Hall for **30 Wrath each**. Recruitment is permanent for that campaign. Buy gear at the Marketplace, then equip it from the dedicated Inventory screen.

Town is a fixed-camera 3D square with a dungeon entrance, Recruitment Hall, Marketplace, and Library. The Marketplace is a separate 3D view with placeholder stalls; Inventory is a separate screen for browsing owned gear and managing heroine loadouts. The Library stores the latest **100** settled campaign battle reports, newest first. Victory, defeat, and draw reports include the verified kill count, time, and Wrath breakdown. Results are not shown as an automatic Town popup.

Wrath is shown at the top right during campaign play. Battles use a **9×10 hex arena**. During placement, available heroines wait on a bench along the bottom; drag one onto a friendly hex to deploy her, drag a deployed heroine to a different friendly hex to reposition, or drag her back to the bench. Combat is automatic after it starts. Every kill earns 5 Wrath; victory adds 25 more. Losses and draws do not remove previously earned Wrath, recruits, equipment, or unlocked encounters.

The three defined encounters unlock in order on victory; unlocked encounters can be replayed. Each heroine can equip one item in each of six slots: Weapon, Boots, Trousers, Body, Amulet, and Head. Replacing an occupied slot returns its previous item to inventory.

## Build and run

Use Rust 1.99 (configured in `mise.toml`), a graphical desktop, and a Vulkan-capable graphics driver. The native window supports Linux X11 and Wayland.

```sh
cargo run
```

The first native build compiles Bevy and can take time. Town square scenery uses the bundled castle-object models and textures; characters and several other scenes still use procedural placeholders. No assets are downloaded at runtime.

### Local pre-recruited test campaign

To test a two-heroine campaign without changing your normal save:

```sh
cargo run -- --test-campaign
```

The first run seeds `target/test-campaign/` from `tests/fixtures/campaign-with-finella.json`. That campaign starts with Aislinn and has Finella already recruited, plus 100 test-only Wrath. Later runs resume that separate test save. The fixture is not modified, and the test campaign never reads or writes the normal XDG/HOME save. Removing the generated `target/test-campaign/` directory causes it to be seeded again.

## Controls

- **Starting selection:** choose any heroine and goddess with the on-screen choices. **1 / 2 / 3** are shortcuts for Aislinn with placeholder Goddess I / II / III.
- **Town:** click a building or use the on-screen controls. **D** enters the highest unlocked encounter.
- **S:** enter the Marketplace. **I:** open Inventory. **Esc** returns to Town from Marketplace, Inventory, Recruitment Hall, or Library.
- **Recruitment Hall:** recruit any heroine not already in your company for 30 Wrath.
- **Placement:** drag a heroine from the bottom bench to friendly ground. Drag a deployed heroine to reposition her or back onto the bench to remove her. Occupied or enemy-side hexes are rejected. **Space** starts the fight.
- **Combat:** automatic after starting; no player orders. Normal campaign combat cannot be abandoned. Unresolved fights draw after 180 simulated seconds; simultaneous elimination is also a draw.
- **T in Town:** enter the isolated AI combat test. It uses Aislinn, Finella, and Atlanta, awards no Wrath, and never changes campaign reports or progression. **Esc** can exit test mode.
- **R:** retry a failed save or recover an available backup on the recovery screen.

## Marketplace goods

| Item | Slot | Cost | Bonus |
| --- | --- | ---: | --- |
| Mistbound Charm | Amulet | 20 Wrath | +25 health |
| Wrathglass Focus | Weapon | 30 Wrath | +4 attack damage |
| Wayfarer's Wrap | Body | 25 Wrath | +0.3 movement speed |
| Ashen Greaves | Boots | 25 Wrath | +0.2 movement speed |
| Duelist's Trousers | Trousers | 25 Wrath | +20 health |
| Gloam Hood | Head | 30 Wrath | +2 attack damage |

Purchases are made only at the Marketplace; equipping and unequipping happen only in Inventory. Both are separate saved transactions. Items must be owned and assigned to a heroine in the campaign roster. Failed writes block further changes until the exact pending transaction is retried.

## Saves and recovery

- The normal Linux save is `$XDG_DATA_HOME/torment/campaign.json`, falling back to `$HOME/.local/share/torment/campaign.json`. Relative/empty XDG paths fall back to HOME.
- Save version 1 campaigns migrate to version 2 without adding recruits or dropping progress. The Library history is empty until new fights are settled.
- Initial choices, recruitment, battle-ID reservations, settled rewards/reports, purchases, and equipment changes are saved before state is committed. Closing during combat resumes the last committed campaign in Town; active combat is not saved.
- Writes use a synced temporary file and atomic rename. `campaign.json.bak` retains the preceding valid checkpoint. Only one process can own a campaign directory at a time.
- Corrupt, unknown-content, or unsupported-version saves are never silently overwritten. Recovery offers a valid backup when possible, or requires explicit start-over confirmation.
- The test campaign uses a separate save directory under `target/`; it does not alter the normal campaign.

## Prototype limits

Character models and non-Town destination scenes are still procedural blockouts. The Town square now uses the supplied modular castle-object kit rather than custom-made art. There is no free-roaming Town, goddess blessings, Aislinn's named abilities/Bran companion, or mid-fight resume. Automated behavior tests remain headless and do not drive UI input, hover, or window layout. The Inventory screen uses placeholder icons and has not had a custom art pass.

## Verification without a window

```sh
cargo test --no-default-features
cargo check --all-targets
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --no-default-features --all-targets -- -D warnings
```

Behavioral tests call the engines, coordinator, and persistence adapter directly, with failure-injecting stores and isolated filesystem directories. They cover all three starting heroines, six-slot equipment and battle bonuses, Marketplace/Inventory command boundaries, the separate pre-recruited test save, report history, migration/recovery, and 20 real win/loss/restart cycles with Aislinn and recruited Finella. The cycles retain the roster, equipment, Wrath, progression, and battle reports. No test initializes Bevy or drives native UI input. `mise run test` selects the same headless engine tests through Nextest.
