use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button, ScrollArea, observe},
};

use super::{GameResource, InputQueue, ViewState};
use crate::app::{AppCommand, AppSnapshot, GameMode, SaveStatus, TownDestination};
use crate::catalog::{self, GODDESSES, HEROINE_IDS};
use crate::domain::{AttackKind, CharacterId, EquipmentSlot, Outcome, Team, UnitId};
use crate::fight::{FightCommand, FightPhase};
use crate::town::{OwnedItem, TownCommand};

#[derive(Component)]
pub(super) struct UiRoot;

#[derive(Component)]
pub(super) struct BenchArea;

#[derive(Component)]
pub(super) struct BenchCard(pub UnitId);

#[derive(Component)]
pub(super) struct InventoryHoverItem {
    description: String,
}

#[derive(Component)]
pub(super) struct InventoryDescription;

type Panel = (
    String,
    Vec<(String, AppCommand)>,
    bool,
    Vec<UnitId>,
    Option<CharacterId>,
    Vec<CharacterId>,
    Vec<OwnedItem>,
);

#[derive(Resource, Default)]
pub(super) struct RenderedUi(Option<Panel>);

pub(super) fn sync(
    mut commands: Commands,
    game: Res<GameResource>,
    mut rendered: ResMut<RenderedUi>,
    roots: Query<Entity, With<UiRoot>>,
    selection: Res<ViewState>,
) {
    let snapshot = game.0.snapshot();
    let (description, actions) = panel(&snapshot);
    let placement = matches!(snapshot.mode, GameMode::Dungeon | GameMode::CombatTest)
        && snapshot
            .fight
            .as_ref()
            .is_some_and(|fight| fight.phase == FightPhase::Placement);
    let bench_units: Vec<_> = snapshot
        .fight
        .as_ref()
        .filter(|_| placement)
        .into_iter()
        .flat_map(|fight| {
            fight
                .units
                .iter()
                .filter(|unit| unit.team == Team::Allies && unit.position.is_none())
                .map(|unit| unit.id)
        })
        .collect();
    let (roster, inventory) = snapshot.town.campaign.as_ref().map_or_else(
        || (Vec::new(), Vec::new()),
        |campaign| (campaign.roster.clone(), campaign.inventory.clone()),
    );
    let next = (
        description.clone(),
        actions.clone(),
        placement,
        bench_units,
        selection.inventory_heroine,
        roster,
        inventory,
    );
    if rendered.0.as_ref() == Some(&next) {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    if let Some(campaign) = &snapshot.town.campaign {
        commands
            .spawn((
                UiRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(18),
                    right: px(18),
                    padding: UiRect::axes(px(16), px(10)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.94)),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Text::new(format!("Wrath: {}", campaign.wrath)),
                    TextFont {
                        font_size: FontSize::Px(22.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.98, 0.83, 0.35)),
                ));
            });
    }

    if placement {
        if let Some(fight) = &snapshot.fight {
            commands
                .spawn((
                    UiRoot,
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(14),
                        left: percent(4),
                        width: percent(92),
                        max_width: px(1180),
                        padding: UiRect::all(px(12)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.94)),
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Text::new("Heroine bench · drag a heroine onto friendly ground; drag her back here to bench"),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.90, 0.85, 0.94)),
                    ));
                    if let Some(message) = &snapshot.message {
                        parent.spawn((
                            Text::new(message.clone()),
                            TextFont {
                                font_size: FontSize::Px(15.0),
                                ..default()
                            },
                            TextColor(Color::srgb(1.0, 0.55, 0.45)),
                        ));
                    }
                    parent
                        .spawn((
                            BenchArea,
                            Node {
                                width: percent(100),
                                min_height: px(82),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: px(12),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.18, 0.14, 0.22, 0.85)),
                        ))
                        .with_children(|bench| {
                            for unit in fight.units.iter().filter(|unit| {
                                unit.team == Team::Allies && unit.position.is_none()
                            }) {
                                let attack = match unit.attack {
                                    AttackKind::Melee => "melee",
                                    AttackKind::Ranged { .. } => "ranged",
                                };
                                bench.spawn((
                                    BenchCard(unit.id),
                                    Node {
                                        min_width: px(190),
                                        min_height: px(62),
                                        padding: UiRect::all(px(10)),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                                    children![(
                                        Text::new(format!(
                                            "{} · {attack} · {}/{} HP",
                                            catalog::character_name(unit.character),
                                            unit.health,
                                            unit.max_health
                                        )),
                                        TextFont {
                                            font_size: FontSize::Px(16.0),
                                            ..default()
                                        }
                                    )],
                                ));
                            }
                        });
                    parent
                        .spawn(Node {
                            width: percent(100),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|controls| {
                            for (label, action) in actions {
                                controls.spawn((
                                    Button,
                                    Node {
                                        min_height: px(40),
                                        padding: UiRect::axes(px(12), px(8)),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                                    children![(
                                        Text::new(label),
                                        TextFont {
                                            font_size: FontSize::Px(15.0),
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
                });
        }
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == TownDestination::Inventory
    {
        if let Some(campaign) = &snapshot.town.campaign {
            let selected_heroine = selection
                .inventory_heroine
                .filter(|heroine| campaign.roster.contains(heroine))
                .or_else(|| campaign.roster.first().copied())
                .unwrap_or(catalog::AISLINN);
            inventory_view(&mut commands, &snapshot, selected_heroine);
        }
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == TownDestination::Marketplace
    {
        marketplace_view(&mut commands, &snapshot);
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == TownDestination::Library
    {
        library_view(&mut commands, &snapshot);
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == TownDestination::Square
    {
        commands
            .spawn((
                UiRoot,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(12),
                    left: percent(4),
                    width: percent(92),
                    max_width: px(1180),
                    padding: UiRect::all(px(8)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: px(8),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.88)),
            ))
            .with_children(|parent| {
                for (label, action) in actions {
                    parent.spawn((
                        Button,
                        Node {
                            min_height: px(38),
                            padding: UiRect::axes(px(10), px(7)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                        children![(
                            Text::new(label),
                            TextFont {
                                font_size: FontSize::Px(14.0),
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
    } else if !matches!(snapshot.mode, GameMode::Dungeon | GameMode::CombatTest) {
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
                    max_height: percent(80),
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
    }
    rendered.0 = Some(next);
}

pub(super) fn inventory_tooltips(
    items: Query<(&Hovered, &InventoryHoverItem)>,
    mut descriptions: Query<&mut Text, With<InventoryDescription>>,
) {
    let description = items
        .iter()
        .find_map(|(hovered, item)| hovered.get().then_some(item.description.as_str()))
        .unwrap_or("Hover over an item tile to see its description.");
    for mut text in &mut descriptions {
        *text = Text::new(description);
    }
}

fn marketplace_view(commands: &mut Commands, snapshot: &AppSnapshot) {
    let stall_names = [
        "Charms and wards",
        "Weapons and focuses",
        "Travel goods",
        "Boots and greaves",
        "Trousers and legwear",
        "Hoods and helms",
    ];
    commands
        .spawn((
            UiRoot,
            ScrollArea,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(12),
                left: percent(4),
                width: percent(92),
                max_width: px(1180),
                max_height: percent(68),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.95)),
        ))
        .with_children(|parent| {
            parent
                .spawn(Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new("Marketplace · browse the stalls"),
                        TextFont {
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                    ));
                    header.spawn((
                        Button,
                        Node {
                            min_height: px(40),
                            padding: UiRect::axes(px(12), px(8)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                        children![(
                            Text::new("Return to Town [Esc]"),
                            TextFont {
                                font_size: FontSize::Px(15.0),
                                ..default()
                            }
                        )],
                        observe(
                            |_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                                queue.0.push(AppCommand::ReturnToTown);
                            },
                        ),
                    ));
                });

            parent.spawn((
                Text::new("Market stalls"),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
            ));
            for (row_index, row) in catalog::ITEMS.chunks(3).enumerate() {
                parent
                    .spawn(Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Stretch,
                        column_gap: px(12),
                        ..default()
                    })
                    .with_children(|stalls| {
                        for (column, item) in row.iter().copied().enumerate() {
                            let stall_name = stall_names
                                .get(row_index * 3 + column)
                                .copied()
                                .unwrap_or("General goods");
                            stalls
                                .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    min_width: px(220),
                                    min_height: px(150),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(8),
                                    padding: UiRect::all(px(12)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.18, 0.14, 0.22, 0.95)),
                            ))
                            .with_children(|stall| {
                                stall.spawn((
                                    Text::new(format!("Stall · {stall_name}")),
                                    TextFont {
                                        font_size: FontSize::Px(16.0),
                                        ..default()
                                    },
                                ));
                                stall.spawn(Text::new(format!(
                                    "{} · {} Wrath\n{} slot · +{} HP · +{} damage · +{:.1} speed",
                                    item.name,
                                    item.price,
                                    item.slot.name(),
                                    item.health_bonus,
                                    item.damage_bonus,
                                    item.speed_bonus
                                )));
                                stall.spawn((
                                    Button,
                                    Node {
                                        min_height: px(38),
                                        padding: UiRect::axes(px(12), px(8)),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                                    children![(Text::new("Buy"), TextFont {
                                        font_size: FontSize::Px(15.0),
                                        ..default()
                                    })],
                                    observe(
                                        move |_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                                            queue.0.push(AppCommand::Town(TownCommand::Buy {
                                                item: item.id,
                                            }));
                                        },
                                    ),
                                ));
                                });
                        }
                    });
            }

            if let Some(message) = &snapshot.message {
                parent.spawn((
                    Text::new(message.clone()),
                    TextColor(Color::srgb(1.0, 0.55, 0.45)),
                ));
            }
        });
}

fn inventory_view(commands: &mut Commands, snapshot: &AppSnapshot, selected_heroine: CharacterId) {
    let Some(campaign) = snapshot.town.campaign.as_ref() else {
        return;
    };

    commands
        .spawn((
            UiRoot,
            ScrollArea,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                bottom: px(14),
                left: percent(4),
                width: percent(92),
                max_width: px(1180),
                max_height: percent(96),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(16)),
                flex_direction: FlexDirection::Column,
                row_gap: px(14),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.96)),
        ))
        .with_children(|parent| {
            parent
                .spawn(Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new("Inventory · manage company gear"),
                        TextFont {
                            font_size: FontSize::Px(24.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.94, 0.83, 0.68)),
                    ));
                    header.spawn((
                        Button,
                        Node {
                            min_height: px(40),
                            padding: UiRect::axes(px(12), px(8)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                        children![(Text::new("Return to Town [Esc]"), TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        })],
                        observe(|_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                            queue.0.push(AppCommand::ReturnToTown);
                        }),
                    ));
                });

            parent
                .spawn(Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Stretch,
                    column_gap: px(14),
                    ..default()
                })
                .with_children(|columns| {
                    columns
                        .spawn((
                            Node {
                                flex_grow: 1.4,
                                min_width: px(500),
                                padding: UiRect::all(px(14)),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(12),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.16, 0.13, 0.16, 0.98)),
                        ))
                        .with_children(|inventory| {
                            inventory.spawn((
                                Text::new(format!("Your Items · {}", campaign.inventory.len())),
                                TextFont {
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                            ));
                            if campaign.inventory.is_empty() {
                                inventory.spawn((
                                    Text::new("No items yet. Visit the Marketplace to buy gear."),
                                    TextFont {
                                        font_size: FontSize::Px(14.0),
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.72, 0.66, 0.61)),
                                ));
                            }
                            for row in campaign.inventory.chunks(3) {
                                inventory
                                    .spawn(Node {
                                        width: percent(100),
                                        flex_direction: FlexDirection::Row,
                                        justify_content: JustifyContent::SpaceBetween,
                                        column_gap: px(10),
                                        ..default()
                                    })
                                    .with_children(|tiles| {
                                        for owned in row {
                                            let Ok(definition) = catalog::item(owned.item) else {
                                                continue;
                                            };
                                            let slot_occupied = campaign.inventory.iter().any(|other| {
                                                other.instance != owned.instance
                                                    && other.equipped_to == Some(selected_heroine)
                                                    && catalog::item(other.item)
                                                        .is_ok_and(|item| item.slot == definition.slot)
                                            });
                                            let can_equip =
                                                owned.equipped_to != Some(selected_heroine);
                                            let status = match owned.equipped_to {
                                                Some(owner) if owner == selected_heroine => {
                                                    "Equipped to this heroine".to_owned()
                                                }
                                                Some(owner) => format!(
                                                    "Transfer from {}",
                                                    catalog::character_name(owner)
                                                ),
                                                None if slot_occupied => {
                                                    "Replace item in this slot".to_owned()
                                                }
                                                None => "Click to equip".to_owned(),
                                            };
                                            let description = format!(
                                                "{} · {}\n+{} health · +{} damage · +{:.1} speed\n{}",
                                                definition.name,
                                                definition.slot.name(),
                                                definition.health_bonus,
                                                definition.damage_bonus,
                                                definition.speed_bonus,
                                                definition.description
                                            );
                                            let mut card = tiles.spawn((
                                                Button,
                                                Hovered(false),
                                                InventoryHoverItem { description },
                                                Node {
                                                    width: px(142),
                                                    height: px(142),
                                                    padding: UiRect::all(px(8)),
                                                    flex_direction: FlexDirection::Column,
                                                    align_items: AlignItems::Center,
                                                    justify_content: JustifyContent::Center,
                                                    row_gap: px(6),
                                                    ..default()
                                                },
                                                BackgroundColor(if can_equip {
                                                    Color::srgb(0.24, 0.20, 0.20)
                                                } else {
                                                    Color::srgb(0.18, 0.17, 0.18)
                                                }),
                                            ));
                                            card.with_children(|tile| {
                                                tile.spawn((
                                                    Text::new(equipment_icon(definition.slot)),
                                                    TextFont {
                                                        font_size: FontSize::Px(38.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::srgb(0.88, 0.70, 0.44)),
                                                ));
                                                tile.spawn((
                                                    Text::new(definition.name),
                                                    TextFont {
                                                        font_size: FontSize::Px(13.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::srgb(0.91, 0.87, 0.82)),
                                                ));
                                                tile.spawn((
                                                    Text::new(status),
                                                    TextFont {
                                                        font_size: FontSize::Px(10.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::srgb(0.74, 0.66, 0.58)),
                                                ));
                                            });
                                            if can_equip {
                                                let instance = owned.instance;
                                                let character = selected_heroine;
                                                let slot = definition.slot;
                                                card.observe(
                                                    move |_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                                                        queue.0.push(AppCommand::Town(TownCommand::Equip {
                                                            instance,
                                                            character,
                                                            slot,
                                                        }));
                                                    },
                                                );
                                            }
                                        }
                                    });
                            }
                            inventory.spawn((
                                InventoryDescription,
                                Text::new("Hover over an item tile to see its description."),
                                Node {
                                    min_height: px(58),
                                    padding: UiRect::all(px(10)),
                                    ..default()
                                },
                                TextFont {
                                    font_size: FontSize::Px(14.0),
                                    ..default()
                                },
                                TextColor(Color::srgb(0.80, 0.74, 0.68)),
                                BackgroundColor(Color::srgba(0.10, 0.09, 0.10, 0.9)),
                            ));
                        });

                    columns
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                min_width: px(360),
                                padding: UiRect::all(px(14)),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(10),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.16, 0.13, 0.16, 0.98)),
                        ))
                        .with_children(|equipment| {
                            equipment.spawn((
                                Text::new("Choose a Heroine"),
                                TextFont {
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                            ));
                            equipment
                                .spawn(Node {
                                    width: percent(100),
                                    flex_direction: FlexDirection::Row,
                                    column_gap: px(8),
                                    ..default()
                                })
                                .with_children(|choices| {
                                    for heroine in &campaign.roster {
                                        let heroine = *heroine;
                                        let chosen = heroine == selected_heroine;
                                        choices.spawn((
                                            Button,
                                            Node {
                                                flex_grow: 1.0,
                                                min_height: px(38),
                                                padding: UiRect::axes(px(6), px(6)),
                                                align_items: AlignItems::Center,
                                                justify_content: JustifyContent::Center,
                                                ..default()
                                            },
                                            BackgroundColor(if chosen {
                                                Color::srgb(0.48, 0.32, 0.21)
                                            } else {
                                                Color::srgb(0.24, 0.20, 0.20)
                                            }),
                                            children![(
                                                Text::new(catalog::character_name(heroine)),
                                                TextFont {
                                                    font_size: FontSize::Px(14.0),
                                                    ..default()
                                                },
                                            )],
                                            observe(
                                                move |_activate: On<Activate>, mut view: ResMut<ViewState>| {
                                                    view.inventory_heroine = Some(heroine);
                                                },
                                            ),
                                        ));
                                    }
                                });
                            equipment.spawn((
                                Text::new(format!(
                                    "{} · selected heroine",
                                    catalog::character_name(selected_heroine)
                                )),
                                TextFont {
                                    font_size: FontSize::Px(14.0),
                                    ..default()
                                },
                                TextColor(Color::srgb(0.80, 0.74, 0.68)),
                            ));
                            for row in EquipmentSlot::ALL.chunks(2) {
                                equipment
                                    .spawn(Node {
                                        width: percent(100),
                                        flex_direction: FlexDirection::Row,
                                        column_gap: px(8),
                                        ..default()
                                    })
                                    .with_children(|slots| {
                                        for equipment_slot in row {
                                            let equipped = campaign.inventory.iter().find(|owned| {
                                                owned.equipped_to == Some(selected_heroine)
                                                    && catalog::item(owned.item)
                                                        .is_ok_and(|item| item.slot == *equipment_slot)
                                            });
                                            let mut slot_card = slots.spawn((
                                                Node {
                                                    flex_grow: 1.0,
                                                    min_height: px(64),
                                                    padding: UiRect::all(px(8)),
                                                    flex_direction: FlexDirection::Column,
                                                    justify_content: JustifyContent::Center,
                                                    row_gap: px(5),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgb(0.12, 0.11, 0.12)),
                                            ));
                                            slot_card.with_children(|slot| {
                                                slot.spawn((
                                                    Text::new(equipment_slot.name()),
                                                    TextFont {
                                                        font_size: FontSize::Px(12.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::srgb(0.76, 0.57, 0.36)),
                                                ));
                                                let item_name = equipped
                                                    .and_then(|owned| catalog::item(owned.item).ok())
                                                    .map_or("Empty", |item| item.name);
                                                slot.spawn((
                                                    Text::new(item_name),
                                                    TextFont {
                                                        font_size: FontSize::Px(13.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::srgb(0.86, 0.82, 0.77)),
                                                ));
                                                if let Some(owned) = equipped {
                                                    let instance = owned.instance;
                                                    slot.spawn((
                                                        Button,
                                                        Node {
                                                            min_height: px(28),
                                                            padding: UiRect::axes(px(8), px(3)),
                                                            align_items: AlignItems::Center,
                                                            justify_content: JustifyContent::Center,
                                                            ..default()
                                                        },
                                                        BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                                                        children![(Text::new("Unequip"), TextFont {
                                                            font_size: FontSize::Px(11.0),
                                                            ..default()
                                                        })],
                                                        observe(
                                                            move |_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                                                                queue.0.push(AppCommand::Town(TownCommand::Unequip {
                                                                    instance,
                                                                }));
                                                            },
                                                        ),
                                                    ));
                                                }
                                            });
                                        }
                                    });
                            }
                        });
                });
        });
}

fn equipment_icon(slot: EquipmentSlot) -> &'static str {
    match slot {
        EquipmentSlot::Weapon => "✦",
        EquipmentSlot::Boots => "♢",
        EquipmentSlot::Trousers => "▤",
        EquipmentSlot::Body => "◇",
        EquipmentSlot::Amulet => "◉",
        EquipmentSlot::Head => "♧",
    }
}

fn library_view(commands: &mut Commands, snapshot: &AppSnapshot) {
    commands
        .spawn((
            UiRoot,
            ScrollArea,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(12),
                left: percent(4),
                width: percent(92),
                max_width: px(1180),
                max_height: percent(72),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.95)),
        ))
        .with_children(|parent| {
            parent
                .spawn(Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new("Library · battle reports"),
                        TextFont {
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                    ));
                    header.spawn((
                        Button,
                        Node {
                            min_height: px(40),
                            padding: UiRect::axes(px(12), px(8)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.29, 0.21, 0.37)),
                        children![(
                            Text::new("Return to Town [Esc]"),
                            TextFont {
                                font_size: FontSize::Px(15.0),
                                ..default()
                            }
                        )],
                        observe(|_activate: On<Activate>, mut queue: ResMut<InputQueue>| {
                            queue.0.push(AppCommand::ReturnToTown);
                        }),
                    ));
                });

            if let Some(campaign) = &snapshot.town.campaign {
                if campaign.battle_reports.is_empty() {
                    parent.spawn(Text::new("No battle reports yet."));
                }
                for report in &campaign.battle_reports {
                    let summary = &report.summary;
                    let outcome = match summary.outcome {
                        Outcome::Victory => "Victory",
                        Outcome::Defeat => "Defeat",
                        Outcome::Draw => "Draw",
                    };
                    let encounter = catalog::encounter(summary.encounter)
                        .map(|definition| definition.name)
                        .unwrap_or("Unknown encounter");
                    parent
                        .spawn((
                            Node {
                                width: percent(100),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(5),
                                padding: UiRect::all(px(12)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.18, 0.14, 0.22, 0.95)),
                        ))
                        .with_children(|entry| {
                            entry.spawn((
                                Text::new(format!("Battle #{} · {outcome}", summary.id.0)),
                                TextFont {
                                    font_size: FontSize::Px(18.0),
                                    ..default()
                                },
                            ));
                            entry.spawn(Text::new(format!(
                                "{encounter} · {} Torment defeated · {} seconds",
                                summary.enemy_kills,
                                summary.elapsed_ticks / crate::fight::TICKS_PER_SECOND
                            )));
                            entry.spawn(Text::new(format!(
                                "Wrath: +{} from kills · +{} victory reward · +{} total",
                                report.reward.kill_wrath,
                                report.reward.victory_wrath,
                                report.reward.total_wrath
                            )));
                        });
                }
            }
            if let Some(message) = &snapshot.message {
                parent.spawn((
                    Text::new(message.clone()),
                    TextColor(Color::srgb(1.0, 0.55, 0.45)),
                ));
            }
        });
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
            text.push_str("Rise against the Torment.\nAislinn and her companions resist a force embodying misogyny and hatred of women.\n\nChoose one starting heroine and a goddess. Other heroines may be recruited later.");
            for heroine in HEROINE_IDS {
                for (index, goddess) in GODDESSES.into_iter().enumerate() {
                    actions.push((
                        format!(
                            "{} + Goddess {} · Begin",
                            catalog::character_name(heroine),
                            index + 1
                        ),
                        AppCommand::Town(TownCommand::NewCampaign { heroine, goddess }),
                    ));
                }
            }
        }
        GameMode::Town => {
            if snapshot.is_test_campaign {
                text.push_str("LOCAL TEST CAMPAIGN · separate repository save\n");
            }
            if let Some(campaign) = &snapshot.town.campaign {
                let roster = campaign
                    .roster
                    .iter()
                    .map(|heroine| catalog::character_name(*heroine))
                    .collect::<Vec<_>>()
                    .join(", ");
                text.push_str(&format!(
                    "Company: {roster}\nGoddess {}\nWrath: {}\n",
                    campaign.goddess.0, campaign.wrath
                ));
            }
            match snapshot.town_destination {
                TownDestination::Square => {
                    text.push_str("\nTown · Safe haven\nChoose a building to visit.\n");
                    actions.push(("Marketplace".into(), AppCommand::OpenMarketplace));
                    actions.push(("Inventory [I]".into(), AppCommand::OpenInventory));
                    actions.push(("Recruitment Hall".into(), AppCommand::OpenRecruitment));
                    actions.push(("Library".into(), AppCommand::OpenLibrary));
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
                TownDestination::Marketplace => {
                    text.push_str("\nMarketplace\nBrowse the market stalls and purchase items.");
                    if let Some(campaign) = &snapshot.town.campaign {
                        for owned in &campaign.inventory {
                            text.push_str(&format!(
                                "\n#{} {:?}",
                                owned.instance.0, owned.equipped_to
                            ));
                        }
                    }
                }
                TownDestination::Inventory => {
                    text.push_str("\nInventory\nBrowse owned items and manage heroine equipment.");
                }
                TownDestination::Recruitment => {
                    text.push_str("\nRecruitment Hall\nRecruit another heroine for 30 Wrath.\n");
                    if let Some(campaign) = &snapshot.town.campaign {
                        for heroine in HEROINE_IDS {
                            if campaign.roster.contains(&heroine) {
                                continue;
                            }
                            let definition = catalog::heroine_definition(heroine)
                                .expect("listed heroine has a recruitment definition");
                            actions.push((
                                format!(
                                    "Recruit {} · {} Wrath",
                                    catalog::character_name(heroine),
                                    definition.recruitment_cost
                                ),
                                AppCommand::Town(TownCommand::Recruit { heroine }),
                            ));
                        }
                    }
                    actions.push(("Return to Town [Esc]".into(), AppCommand::ReturnToTown));
                }
                TownDestination::Library => {
                    text.push_str("\nLibrary\nBattle reports are ordered newest first.");
                    if let Some(campaign) = &snapshot.town.campaign {
                        for report in &campaign.battle_reports {
                            text.push_str(&format!(
                                "\n{}:{:?}:{}",
                                report.summary.id.0,
                                report.summary.outcome,
                                report.reward.total_wrath
                            ));
                        }
                    }
                }
            }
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
                    FightPhase::Placement => {
                        "Placement: drag heroines from the bottom bench onto friendly ground.\n"
                    }
                    FightPhase::Fighting => "Automatic combat: no orders until it ends.\n",
                    FightPhase::Finished => "Fight complete. Returning to Town.\n",
                });
            }
            if snapshot
                .fight
                .as_ref()
                .is_some_and(|fight| fight.phase == FightPhase::Placement)
            {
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
