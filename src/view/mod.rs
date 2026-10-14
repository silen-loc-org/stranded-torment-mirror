//! Native view: input becomes commands; snapshots become disposable visuals.

mod input;
mod scene;
mod town_scene;
mod ui;

use bevy::prelude::*;

use crate::app::{AppCommand, AppEvent, Game};
use crate::domain::UnitId;
use crate::fight::FightEvent;
use crate::persistence::{FileCampaignStore, SaveError};

#[derive(Resource)]
struct GameResource(Game<FileCampaignStore>);

#[derive(Resource, Default)]
struct InputQueue(Vec<AppCommand>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragSource {
    Bench,
    Arena,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DragState {
    pub(super) unit: UnitId,
    pub(super) source: DragSource,
}

#[derive(Resource, Default)]
struct ViewState {
    selected: Option<UnitId>,
    inventory_heroine: Option<crate::domain::CharacterId>,
    dragging: Option<DragState>,
    now: f64,
    attack_until: std::collections::BTreeMap<UnitId, f64>,
    damage_until: std::collections::BTreeMap<UnitId, f64>,
}

pub fn run(store: FileCampaignStore) -> Result<(), SaveError> {
    let game = Game::load(store)?;
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Torment — persistent campaign".into(),
                resolution: (1280, 800).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(GameResource(game))
        .init_resource::<InputQueue>()
        .init_resource::<ViewState>()
        .init_resource::<scene::RenderedScene>()
        .init_resource::<ui::RenderedUi>()
        .add_systems(Startup, scene::setup)
        .add_systems(
            Update,
            (
                input::keyboard,
                input::pointer,
                apply_input,
                scene::sync,
                ui::sync,
                ui::inventory_tooltips,
            )
                .chain(),
        )
        .run();
    Ok(())
}

fn apply_input(
    mut game: ResMut<GameResource>,
    mut queue: ResMut<InputQueue>,
    mut selection: ResMut<ViewState>,
    time: Res<Time>,
) {
    let previous_mode = game.0.snapshot().mode;
    selection.now = time.elapsed_secs_f64();
    let mut events = Vec::new();
    for command in queue.0.drain(..) {
        events.extend(game.0.receive(command));
    }
    events.extend(game.0.advance(time.delta_secs_f64()));
    let until = selection.now + 0.15;
    for event in events {
        match event {
            AppEvent::Fight(FightEvent::AttackStarted { attacker, .. }) => {
                selection.attack_until.insert(attacker, until);
            }
            AppEvent::Fight(FightEvent::Damaged { unit, .. }) => {
                selection.damage_until.insert(unit, until);
            }
            _ => {}
        }
    }
    if previous_mode != game.0.snapshot().mode {
        selection.selected = None;
        selection.dragging = None;
        selection.attack_until.clear();
        selection.damage_until.clear();
    }
}
