use bevy::{
    prelude::*,
    ui_widgets::{Activate, Button, ScrollArea, observe},
};

use super::{GameResource, InputQueue, ViewState};
use crate::app::{AppCommand, AppSnapshot, GameMode, SaveStatus};
use crate::catalog::{self, AISLINN, GODDESSES};
use crate::domain::{AttackKind, HexSlot, Outcome, Team};
use crate::fight::{FightCommand, FightPhase};
use crate::town::TownCommand;

#[derive(Component)]
pub(super) struct UiRoot;

type Panel = (String, Vec<(String, AppCommand)>, bool);

#[derive(Resource, Default)]
pub(super) struct RenderedUi(Option<Panel>);

pub(super) fn sync(
    mut commands: Commands,
    game: Res<GameResource>,
    mut rendered: ResMut<RenderedUi>,
    selection: Res<ViewState>,
    roots: Query<Entity, With<UiRoot>>,
) {
    let snapshot = game.0.snapshot();
    let (mut description, actions) = panel(&snapshot);
    let placement = matches!(snapshot.mode, GameMode::Dungeon | GameMode::CombatTest)
        && snapshot
            .fight
            .as_ref()
            .is_some_and(|fight| fight.phase == FightPhase::Placement);
    if placement {
        let selected = selection.selected.and_then(|id| {
            snapshot
                .fight
                .as_ref()?
                .units
                .iter()
                .find(|unit| unit.id == id)
        });
        if let Some(unit) = selected {
            description.push_str(&format!(
                "\n{} selected: click a friendly hex.",
                catalog::character_name(unit.character)
            ));
        } else {
            description.push_str("\nSelect an ally, then click a friendly hex.");
        }
    }
    let next = (description.clone(), actions.clone(), placement);
    if rendered.0.as_ref() == Some(&next) {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    commands
        .spawn((
            UiRoot,
            ScrollArea,
            Node {
                position_type: PositionType::Absolute,
                top: px(20),
                left: px(20),
                width: px(360),
                max_width: percent(95),
                max_height: percent(94),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.94)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(description),
                Node {
                    flex_shrink: 0.0,
                    ..default()
                },
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(0.90, 0.85, 0.94)),
            ));
            if placement && let Some(fight) = &snapshot.fight {
                for unit in fight.units.iter().filter(|unit| unit.team == Team::Allies) {
                    let id = unit.id;
                    parent.spawn((
                        Button,
                        Node {
                            min_height: px(44),
                            padding: UiRect::all(px(10)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                        children![(
                            Text::new(format!(
                                "Select {}",
                                catalog::character_name(unit.character)
                            )),
                            TextFont {
                                font_size: FontSize::Px(16.0),
                                ..default()
                            }
                        )],
                        observe(
                            move |_activate: On<Activate>, mut selection: ResMut<ViewState>| {
                                selection.selected = Some(id);
                            },
                        ),
                    ));
                }
            }
            for (label, action) in actions {
                parent.spawn((
                    Button,
                    Node {
                        min_height: px(44),
                        padding: UiRect::all(px(10)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                    children![(
                        Text::new(label),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        }
                    )],
                    observe(
                        move |_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                            queue.0.push(action.clone());
                        },
                    ),
                ));
            }
        });
    rendered.0 = Some(next);
}

fn panel(snapshot: &AppSnapshot) -> (String, Vec<(String, AppCommand)>) {
    let mut text =
        "TORMENT\nPersistent resistance\nScroll this panel for controls/equipment.\n".to_owned();
    text.push_str(match snapshot.save_status {
        SaveStatus::NotCreated => "No campaign saved yet.\n\n",
        SaveStatus::Saved => "Campaign checkpoint saved to disk.\n\n",
        SaveStatus::Failed => "SAVE FAILED — pending progress is not on disk.\n\n",
        SaveStatus::RecoveryRequired => "Campaign needs recovery. No overwrite performed.\n\n",
    });
    let mut actions = Vec::new();
    match snapshot.mode {
        GameMode::Selection => {
            text.push_str("Rise against the Torment.\nAislinn and her companions resist a force embodying misogyny and hatred of women.\n\nChoose Aislinn and a goddess. Blessings are not defined yet.");
            for (index, goddess) in GODDESSES.into_iter().enumerate() {
                actions.push((
                    format!("Aislinn + Goddess {} · Begin [{}]", index + 1, index + 1),
                    AppCommand::Town(TownCommand::NewCampaign {
                        heroine: AISLINN,
                        goddess,
                    }),
                ));
            }
        }
        GameMode::Town => {
            if let Some(campaign) = &snapshot.town.campaign {
                text.push_str(&format!("Town · Safe haven\nAislinn · Goddess {}\nWrath: {}\n\nShop building: left\nDungeon entrance: right\n", campaign.goddess.0, campaign.wrath));
            }
            if let Some((summary, reward)) = &snapshot.last_result {
                if snapshot.last_result_is_test {
                    text.push_str("\nCombat test result: no campaign rewards or changes.\n");
                }
                let message = match summary.outcome {
                    Outcome::Victory => "Victory against the Torment.\nYou will not be silenced.",
                    Outcome::Defeat => {
                        "The Torment won this fight.\nYour resistance does not end here."
                    }
                    Outcome::Draw => "Neither side prevailed.\nRegroup in Town.",
                };
                text.push_str(&format!("\n{message}\n{} enemies defeated\n+{} Wrath from kills · +{} for victory\nTotal earned: {}\n", summary.enemy_kills, reward.kill_wrath, reward.victory_wrath, reward.total_wrath));
                actions.push(("Dismiss result".into(), AppCommand::DismissResult));
            }
            if snapshot.shop_open {
                text.push_str(
                    "\nThe Ashen Market\nTwo equipment slots · no duplicate equipped item types.\n",
                );
                for item in catalog::ITEMS {
                    text.push_str(&format!(
                        "{}: +{} HP, +{} damage, +{:.1} speed\n",
                        item.name, item.health_bonus, item.damage_bonus, item.speed_bonus
                    ));
                    actions.push((
                        format!("Buy {} · {} Wrath", item.name, item.price),
                        AppCommand::Town(TownCommand::Buy { item: item.id }),
                    ));
                }
                if let Some(campaign) = &snapshot.town.campaign {
                    text.push_str("\nOwned equipment:\n");
                    if campaign.inventory.is_empty() {
                        text.push_str("No items yet.\n");
                    }
                    for owned in &campaign.inventory {
                        if let Ok(item) = catalog::item(owned.item) {
                            text.push_str(&format!(
                                "#{} {}{}\n",
                                owned.instance.0,
                                item.name,
                                if owned.equipped_to.is_some() {
                                    " · equipped"
                                } else {
                                    " · inventory"
                                }
                            ));
                            let command = if owned.equipped_to.is_some() {
                                TownCommand::Unequip {
                                    instance: owned.instance,
                                }
                            } else {
                                TownCommand::Equip {
                                    instance: owned.instance,
                                    character: AISLINN,
                                }
                            };
                            actions.push((
                                format!(
                                    "{} #{} {}",
                                    if owned.equipped_to.is_some() {
                                        "Unequip"
                                    } else {
                                        "Equip"
                                    },
                                    owned.instance.0,
                                    item.name
                                ),
                                AppCommand::Town(command),
                            ));
                        }
                    }
                }
                actions.push(("Close shop [Esc]".into(), AppCommand::CloseShop));
            } else {
                actions.push(("Open shop [S]".into(), AppCommand::OpenShop));
            }
            if let Some(campaign) = &snapshot.town.campaign {
                for encounter in catalog::ENCOUNTERS
                    .iter()
                    .filter(|encounter| encounter.id.0 <= campaign.highest_unlocked.0)
                {
                    actions.push((
                        format!("Dungeon {} · {}", encounter.id.0, encounter.name),
                        AppCommand::Town(TownCommand::EnterDungeon {
                            encounter: encounter.id,
                        }),
                    ));
                }
            }
            actions.push((
                "AI combat test [T] — no rewards".into(),
                AppCommand::StartCombatTest,
            ));
        }
        GameMode::Dungeon | GameMode::CombatTest => {
            text.push_str("Against the Torment\nThey would silence you.\n\n");
            if snapshot.mode == GameMode::CombatTest {
                text.push_str("AI TEST · temporary roster · no campaign changes\n");
            }
            if let Some(fight) = &snapshot.fight {
                if let Ok(encounter) = catalog::encounter(fight.encounter) {
                    text.push_str(&format!("{}\n", encounter.name));
                }
                text.push_str(match fight.phase {
                    FightPhase::Placement => "Placement: choose a friendly hex, then start.\n",
                    FightPhase::Fighting => "Automatic combat: no orders until it ends.\n",
                    FightPhase::Finished => "Fight complete. Returning to Town.\n",
                });
                text.push_str(&format!(
                    "Elapsed: {}s\n",
                    fight.ticks / crate::fight::TICKS_PER_SECOND
                ));
                for unit in &fight.units {
                    let state = if unit.health == 0 {
                        " · fallen"
                    } else if unit.position.is_none() {
                        " · bench"
                    } else {
                        ""
                    };
                    text.push_str(&format!(
                        "{} [{}]: {}/{} HP{state}\n",
                        catalog::character_name(unit.character),
                        match unit.attack {
                            AttackKind::Melee => "melee",
                            AttackKind::Ranged { .. } => "ranged",
                        },
                        unit.health,
                        unit.max_health
                    ));
                }
            }
            if snapshot
                .fight
                .as_ref()
                .is_some_and(|fight| fight.phase == FightPhase::Placement)
            {
                if let Some(fight) = &snapshot.fight {
                    for (index, unit) in fight
                        .units
                        .iter()
                        .filter(|unit| unit.team == Team::Allies)
                        .enumerate()
                    {
                        let slot = [
                            HexSlot { column: 3, row: 6 },
                            HexSlot { column: 2, row: 4 },
                            HexSlot { column: 5, row: 7 },
                        ][index];
                        actions.push((
                            format!(
                                "Quick-deploy {} [P: all]",
                                catalog::character_name(unit.character)
                            ),
                            AppCommand::Fight(FightCommand::Place {
                                unit: unit.id,
                                slot,
                            }),
                        ));
                        actions.push((
                            format!("Bench {}", catalog::character_name(unit.character)),
                            AppCommand::Fight(FightCommand::Bench { unit: unit.id }),
                        ));
                    }
                }
                actions.push((
                    "Start Battle [Space]".into(),
                    AppCommand::Fight(FightCommand::Start),
                ));
                actions.push(("Return to Town [Esc]".into(), AppCommand::ReturnToTown));
            }
            if snapshot.mode == GameMode::CombatTest
                && snapshot
                    .fight
                    .as_ref()
                    .is_some_and(|fight| fight.phase == FightPhase::Fighting)
            {
                actions.push(("Exit test [Esc]".into(), AppCommand::ReturnToTown));
            }
        }
        GameMode::SaveBlocked => {
            text.push_str(
                "Storage failed. No new fight or purchase is allowed until retry succeeds.",
            );
            actions.push(("Retry storage [R]".into(), AppCommand::RetrySave));
        }
        GameMode::Recovery => {
            text.push_str("This campaign cannot be loaded safely. Recover the last valid backup, or explicitly confirm starting over. Recovery may roll back to an earlier checkpoint.\n");
            if snapshot.backup_available {
                actions.push(("Recover backup [R]".into(), AppCommand::RecoverBackup));
            }
            actions.push((
                "Confirm start over — replace unreadable save".into(),
                AppCommand::ConfirmStartOver,
            ));
        }
    }
    if let Some(message) = &snapshot.message {
        text.push_str(&format!("\n\n{message}"));
    }
    (text, actions)
}
