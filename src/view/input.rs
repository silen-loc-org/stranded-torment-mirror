use bevy::prelude::*;

use super::ui::UiRoot;
use super::{GameResource, InputQueue, ViewState};
use crate::app::{AppCommand, GameMode};
use crate::catalog::{AISLINN, FIRST_ENCOUNTER, GODDESSES};
use crate::domain::{HexSlot, UnitId};
use crate::fight::{FightCommand, FightPhase};
use crate::town::TownCommand;
use bevy::window::PrimaryWindow;

pub(super) fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    game: Res<GameResource>,
    mut queue: ResMut<InputQueue>,
    mut selection: ResMut<ViewState>,
) {
    let snapshot = game.0.snapshot();
    match snapshot.mode {
        GameMode::Selection => {
            for (index, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
                .into_iter()
                .enumerate()
            {
                if keys.just_pressed(key) {
                    queue.0.push(AppCommand::Town(TownCommand::NewCampaign {
                        heroine: AISLINN,
                        goddess: GODDESSES[index],
                    }));
                }
            }
        }
        GameMode::Town => {
            if keys.just_pressed(KeyCode::KeyD) {
                queue.0.push(AppCommand::Town(TownCommand::EnterDungeon {
                    encounter: snapshot
                        .town
                        .campaign
                        .as_ref()
                        .map_or(FIRST_ENCOUNTER, |campaign| campaign.highest_unlocked),
                }));
            }
            if keys.just_pressed(KeyCode::KeyT) {
                queue.0.push(AppCommand::StartCombatTest);
            }
            if keys.just_pressed(KeyCode::KeyS) {
                queue.0.push(AppCommand::OpenShop);
            }
            if keys.just_pressed(KeyCode::Escape) {
                queue.0.push(AppCommand::CloseShop);
                queue.0.push(AppCommand::DismissResult);
            }
        }
        GameMode::Dungeon | GameMode::CombatTest => {
            if snapshot.mode == GameMode::CombatTest && keys.just_pressed(KeyCode::Escape) {
                queue.0.push(AppCommand::ReturnToTown);
                return;
            }
            if snapshot
                .fight
                .as_ref()
                .is_some_and(|fight| fight.phase == FightPhase::Placement)
            {
                if keys.just_pressed(KeyCode::KeyP) {
                    selection.selected = Some(UnitId(1));
                    if let Some(fight) = &snapshot.fight {
                        for (index, unit) in fight
                            .units
                            .iter()
                            .filter(|unit| unit.team == crate::domain::Team::Allies)
                            .enumerate()
                        {
                            let slot = [
                                HexSlot { column: 3, row: 6 },
                                HexSlot { column: 2, row: 4 },
                                HexSlot { column: 5, row: 7 },
                            ][index];
                            queue.0.push(AppCommand::Fight(FightCommand::Place {
                                unit: unit.id,
                                slot,
                            }));
                        }
                    }
                }
                if keys.just_pressed(KeyCode::Space) {
                    queue.0.push(AppCommand::Fight(FightCommand::Start));
                }
                if keys.just_pressed(KeyCode::Escape) {
                    queue.0.push(AppCommand::ReturnToTown);
                }
            }
        }
        GameMode::SaveBlocked => {
            if keys.just_pressed(KeyCode::KeyR) {
                queue.0.push(AppCommand::RetrySave);
            }
        }
        GameMode::Recovery => {
            if keys.just_pressed(KeyCode::KeyR) && snapshot.backup_available {
                queue.0.push(AppCommand::RecoverBackup);
            }
            // Starting over requires an explicitly labelled UI confirmation.
        }
    }
}

pub(super) fn pointer(
    buttons: Res<ButtonInput<MouseButton>>,
    game: Res<GameResource>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    panels: Query<(&ComputedNode, &UiGlobalTransform), With<UiRoot>>,
    mut selection: ResMut<ViewState>,
    mut queue: ResMut<InputQueue>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let snapshot = game.0.snapshot();
    if !matches!(
        snapshot.mode,
        GameMode::Dungeon | GameMode::CombatTest | GameMode::Town
    ) {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if panels
        .iter()
        .any(|(node, transform)| node.contains_point(*transform, cursor * window.scale_factor()))
    {
        return;
    }
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(transform, cursor) else {
        return;
    };
    if snapshot.mode == GameMode::Town {
        let buildings = [
            (super::scene::SHOP_POSITION, AppCommand::OpenShop),
            (
                super::scene::DUNGEON_POSITION,
                AppCommand::Town(TownCommand::EnterDungeon {
                    encounter: snapshot
                        .town
                        .campaign
                        .as_ref()
                        .map_or(FIRST_ENCOUNTER, |campaign| campaign.highest_unlocked),
                }),
            ),
        ];
        let hit = buildings
            .into_iter()
            .filter_map(|(position, command)| {
                box_hit(
                    ray,
                    Vec3::new(position.x - 1.52, 0.0, position.z - 1.52),
                    Vec3::new(position.x + 1.52, 3.05, position.z + 1.52),
                )
                .map(|distance| (distance, command))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0));
        if let Some((_, command)) = hit {
            queue.0.push(command);
        }
        return;
    }
    let Some(fight) = snapshot
        .fight
        .filter(|fight| fight.phase == FightPhase::Placement)
    else {
        return;
    };
    // Unit selection is presentation-only. Deployment validity belongs to FightEngine.
    for unit in &fight.units {
        if unit.team == crate::domain::Team::Allies
            && let Some(position) = unit.position
            && let Ok(screen) =
                camera.world_to_viewport(transform, Vec3::new(position.x, 0.65, position.z))
            && screen.distance(cursor) <= 24.0
        {
            selection.selected = Some(unit.id);
            return;
        }
    }
    let Some(unit) = selection.selected else {
        return;
    };
    if ray.direction.y.abs() <= f32::EPSILON {
        return;
    }
    let distance = (0.05 - ray.origin.y) / ray.direction.y;
    if distance < 0.0 {
        return;
    }
    let point = ray.get_point(distance);
    let position = crate::domain::Position {
        x: point.x,
        z: point.z,
    };
    let slot = (0..8)
        .flat_map(|row| (0..7).map(move |column| HexSlot { column, row }))
        .min_by(|left, right| {
            left.center()
                .distance(position)
                .total_cmp(&right.center().distance(position))
        });
    if let Some(slot) = slot.filter(|slot| {
        let center = slot.center();
        let x = (position.x - center.x).abs();
        let z = (position.z - center.z).abs();
        // Point-up hex, matching the rotated six-sided scene mesh.
        x <= 0.55 * 3.0_f32.sqrt() / 2.0 && z + x / 3.0_f32.sqrt() <= 0.55
    }) {
        queue
            .0
            .push(AppCommand::Fight(FightCommand::Place { unit, slot }));
    }
}

fn box_hit(ray: Ray3d, minimum: Vec3, maximum: Vec3) -> Option<f32> {
    let mut near = 0.0_f32;
    let mut far = f32::INFINITY;
    for axis in 0..3 {
        let origin = ray.origin[axis];
        let direction = ray.direction[axis];
        if direction.abs() <= f32::EPSILON {
            if origin < minimum[axis] || origin > maximum[axis] {
                return None;
            }
            continue;
        }
        let a = (minimum[axis] - origin) / direction;
        let b = (maximum[axis] - origin) / direction;
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if far < near {
            return None;
        }
    }
    Some(near)
}
