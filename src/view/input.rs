use bevy::prelude::*;

use super::ui::{BenchArea, BenchCard, UiRoot};
use super::{DragSource, DragState, GameResource, InputQueue, ViewState};
use crate::app::{AppCommand, GameMode, TownDestination};
use crate::catalog::{AISLINN, FIRST_ENCOUNTER, GODDESSES};
use crate::domain::{ALLY_FIRST_ROW, ARENA_COLUMNS, ARENA_ROWS, HexSlot, Position, Team};
use crate::fight::{FightCommand, FightPhase};
use crate::town::TownCommand;
use bevy::ecs::system::SystemParam;
use bevy::window::PrimaryWindow;

#[derive(SystemParam)]
pub(super) struct PointerTargets<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera3d>>,
    panels: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<UiRoot>>,
    bench_cards: Query<
        'w,
        's,
        (
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static BenchCard,
        ),
    >,
    bench_areas:
        Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<BenchArea>>,
}

pub(super) fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    game: Res<GameResource>,
    mut queue: ResMut<InputQueue>,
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
            let town_square = snapshot.town_destination == TownDestination::Square;
            if town_square && keys.just_pressed(KeyCode::KeyD) {
                queue.0.push(AppCommand::Town(TownCommand::EnterDungeon {
                    encounter: snapshot
                        .town
                        .campaign
                        .as_ref()
                        .map_or(FIRST_ENCOUNTER, |campaign| campaign.highest_unlocked),
                }));
            }
            if town_square && keys.just_pressed(KeyCode::KeyT) {
                queue.0.push(AppCommand::StartCombatTest);
            }
            if town_square && keys.just_pressed(KeyCode::KeyS) {
                queue.0.push(AppCommand::OpenMarketplace);
            }
            if town_square && keys.just_pressed(KeyCode::KeyI) {
                queue.0.push(AppCommand::OpenInventory);
            }
            if keys.just_pressed(KeyCode::Escape) {
                if snapshot.town_destination != TownDestination::Square {
                    queue.0.push(AppCommand::ReturnToTown);
                }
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
    targets: PointerTargets,
    mut selection: ResMut<ViewState>,
    mut queue: ResMut<InputQueue>,
) {
    let snapshot = game.0.snapshot();
    if !matches!(
        snapshot.mode,
        GameMode::Dungeon | GameMode::CombatTest | GameMode::Town
    ) {
        selection.dragging = None;
        return;
    }
    let Ok(window) = targets.windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let ui_cursor = cursor * window.scale_factor();
    let over_bench = targets
        .bench_areas
        .iter()
        .any(|(node, transform)| node.contains_point(*transform, ui_cursor));

    if buttons.just_released(MouseButton::Left)
        && let Some(drag) = selection.dragging.take()
    {
        if drag.source == DragSource::Arena && over_bench {
            queue
                .0
                .push(AppCommand::Fight(FightCommand::Bench { unit: drag.unit }));
            return;
        }
        if targets
            .panels
            .iter()
            .any(|(node, transform)| node.contains_point(*transform, ui_cursor))
        {
            return;
        }
        if !snapshot
            .fight
            .as_ref()
            .is_some_and(|fight| fight.phase == FightPhase::Placement)
        {
            return;
        }
        let Ok((camera, transform)) = targets.cameras.single() else {
            return;
        };
        if let Some(slot) =
            slot_under_cursor(camera, transform, cursor).filter(|slot| slot.row >= ALLY_FIRST_ROW)
        {
            selection.selected = Some(drag.unit);
            queue.0.push(AppCommand::Fight(FightCommand::Place {
                unit: drag.unit,
                slot,
            }));
        }
        return;
    }

    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let placement = snapshot
        .fight
        .as_ref()
        .filter(|fight| fight.phase == FightPhase::Placement);
    if placement.is_some()
        && let Some((_, _, card)) = targets
            .bench_cards
            .iter()
            .find(|(node, transform, _)| node.contains_point(**transform, ui_cursor))
    {
        selection.selected = Some(card.0);
        selection.dragging = Some(DragState {
            unit: card.0,
            source: DragSource::Bench,
        });
        return;
    }
    if targets
        .panels
        .iter()
        .any(|(node, transform)| node.contains_point(*transform, ui_cursor))
    {
        return;
    }
    let Ok((camera, transform)) = targets.cameras.single() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(transform, cursor) else {
        return;
    };
    if snapshot.mode == GameMode::Town && snapshot.town_destination == TownDestination::Square {
        let highest_unlocked = snapshot
            .town
            .campaign
            .as_ref()
            .map_or(FIRST_ENCOUNTER, |campaign| campaign.highest_unlocked);
        let hit = super::town_scene::TOWN_LANDMARKS
            .into_iter()
            .filter_map(|landmark| {
                box_hit(ray, landmark.hitbox_min, landmark.hitbox_max)
                    .map(|distance| (distance, landmark.id))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0));
        if let Some((_, landmark)) = hit {
            queue.0.push(super::town_scene::landmark_command(
                landmark,
                highest_unlocked,
            ));
        }
        return;
    }
    let Some(fight) = placement else {
        return;
    };
    for unit in &fight.units {
        if unit.team == Team::Allies
            && let Some(position) = unit.position
            && let Ok(screen) =
                camera.world_to_viewport(transform, Vec3::new(position.x, 0.65, position.z))
            && screen.distance(cursor) <= 24.0
        {
            selection.selected = Some(unit.id);
            selection.dragging = Some(DragState {
                unit: unit.id,
                source: DragSource::Arena,
            });
            return;
        }
    }
}

fn slot_under_cursor(
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
) -> Option<HexSlot> {
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    if ray.direction.y.abs() <= f32::EPSILON {
        return None;
    }
    let distance = (0.05 - ray.origin.y) / ray.direction.y;
    if distance < 0.0 {
        return None;
    }
    let point = ray.get_point(distance);
    let position = Position {
        x: point.x,
        z: point.z,
    };
    let slot = (0..ARENA_ROWS)
        .flat_map(|row| (0..ARENA_COLUMNS).map(move |column| HexSlot { column, row }))
        .min_by(|left, right| {
            left.center()
                .distance(position)
                .total_cmp(&right.center().distance(position))
        });
    slot.filter(|slot| {
        let center = slot.center();
        let x = (position.x - center.x).abs();
        let z = (position.z - center.z).abs();
        // Point-up hex, matching the rotated six-sided scene mesh.
        x <= 0.55 * 3.0_f32.sqrt() / 2.0 && z + x / 3.0_f32.sqrt() <= 0.55
    })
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
