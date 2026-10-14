use bevy::prelude::*;

use super::{GameResource, ViewState, town_scene};
use crate::app::GameMode;
use crate::catalog;
use crate::domain::{ALLY_FIRST_ROW, ARENA_COLUMNS, ARENA_ROWS, AttackKind, HexSlot, Team, UnitId};
use crate::fight::{FightSnapshot, UnitSnapshot};

#[derive(Component)]
pub(super) struct SceneObject;

#[derive(Component)]
pub(super) enum Visual {
    Unit(UnitId),
    Health(UnitId),
    Projectile(u64),
}

#[derive(Resource)]
pub(super) struct SceneAssets {
    cube: Handle<Mesh>,
    hex: Handle<Mesh>,
    heroine: Handle<Mesh>,
    enemy: Handle<Mesh>,
    roof: Handle<Mesh>,
    projectile: Handle<Mesh>,
    stone: Handle<StandardMaterial>,
    tile: Handle<StandardMaterial>,
    deployment: Handle<StandardMaterial>,
    shop: Handle<StandardMaterial>,
    darkness: Handle<StandardMaterial>,
    spite: Handle<StandardMaterial>,
    violet: Handle<StandardMaterial>,
    blade: Handle<StandardMaterial>,
    archer: Handle<StandardMaterial>,
    ally_shot: Handle<StandardMaterial>,
    enemy_shot: Handle<StandardMaterial>,
    attack_flash: Handle<StandardMaterial>,
    damage_flash: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
pub(super) struct RenderedScene(Option<SceneKind>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SceneKind {
    Town,
    Dungeon,
    Marketplace,
    Inventory,
    Recruitment,
    Library,
}

pub(super) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(SceneAssets {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        hex: meshes.add(Cylinder::new(0.55, 0.08).mesh().resolution(6)),
        heroine: meshes.add(Capsule3d::new(0.22, 0.6)),
        enemy: meshes.add(Cone::new(0.24, 1.3)),
        roof: meshes.add(Cone::new(0.38, 1.3)),
        projectile: meshes.add(Sphere::new(0.10).mesh().uv(8, 6)),
        stone: materials.add(Color::srgb(0.23, 0.22, 0.27)),
        tile: materials.add(Color::srgb(0.38, 0.34, 0.39)),
        deployment: materials.add(Color::srgb(0.34, 0.32, 0.46)),
        shop: materials.add(Color::srgb(0.58, 0.38, 0.30)),
        darkness: materials.add(Color::srgb(0.07, 0.035, 0.09)),
        spite: materials.add(Color::srgb(0.19, 0.025, 0.075)),
        violet: materials.add(Color::srgb(0.67, 0.49, 0.80)),
        blade: materials.add(Color::srgb(0.8, 0.63, 0.3)),
        archer: materials.add(Color::srgb(0.3, 0.65, 0.45)),
        ally_shot: materials.add(StandardMaterial {
            base_color: Color::srgb(0.5, 0.85, 1.0),
            unlit: true,
            ..default()
        }),
        enemy_shot: materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.15, 0.25),
            unlit: true,
            ..default()
        }),
        attack_flash: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.8, 0.3),
            unlit: true,
            ..default()
        }),
        damage_flash: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.15, 0.25),
            unlit: true,
            ..default()
        }),
    });
    commands.insert_resource(town_scene::load_town_assets(&asset_server));
    commands.spawn((
        Camera3d::default(),
        // The arena fills the view; the camera stays fixed through placement
        // and combat.
        Transform::from_xyz(0.0, 10.0, 12.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        PointLight {
            shadow_maps_enabled: true,
            intensity: 2_000_000.0,
            range: 40.0,
            ..default()
        },
        Transform::from_xyz(-3.0, 8.0, 4.0),
    ));
}

pub(super) fn sync(
    mut commands: Commands,
    game: Res<GameResource>,
    assets: Res<SceneAssets>,
    town_assets: Res<town_scene::TownAssets>,
    mut rendered: ResMut<RenderedScene>,
    selection: Res<ViewState>,
    objects: Query<Entity, With<SceneObject>>,
    mut visuals: Query<(
        Entity,
        &Visual,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let snapshot = game.0.snapshot();
    let dungeon = matches!(snapshot.mode, GameMode::Dungeon | GameMode::CombatTest)
        || (snapshot.mode == GameMode::SaveBlocked && snapshot.fight.is_some());
    let scene = if dungeon {
        SceneKind::Dungeon
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == crate::app::TownDestination::Recruitment
    {
        SceneKind::Recruitment
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == crate::app::TownDestination::Marketplace
    {
        SceneKind::Marketplace
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == crate::app::TownDestination::Inventory
    {
        SceneKind::Inventory
    } else if snapshot.mode == GameMode::Town
        && snapshot.town_destination == crate::app::TownDestination::Library
    {
        SceneKind::Library
    } else {
        SceneKind::Town
    };
    let changed = rendered.0 != Some(scene);
    if changed {
        for entity in &objects {
            commands.entity(entity).despawn();
        }
        build_environment(&mut commands, &assets, &town_assets, scene);
        rendered.0 = Some(scene);
    }
    let Some(fight) = snapshot.fight.filter(|_| scene == SceneKind::Dungeon) else {
        return;
    };
    if !changed {
        for (entity, visual, mut transform, mut material) in &mut visuals {
            if let Some(next) = visual_transform(&fight, visual, selection.selected) {
                *transform = next;
                if let Visual::Unit(id) = visual
                    && let Some(unit) = fight.units.iter().find(|unit| unit.id == *id)
                {
                    *material = MeshMaterial3d(unit_material(unit, &assets, &selection).clone());
                }
            } else {
                commands.entity(entity).despawn();
            }
        }
    }
    // Assets and scene entities are reused as combat advances; only new/removed
    // units and projectiles change entity topology. No per-tick scene rebuild.
    for unit in &fight.units {
        let visual = Visual::Unit(unit.id);
        let Some(transform) = visual_transform(&fight, &visual, selection.selected) else {
            continue;
        };
        if changed
            || !visuals
                .iter()
                .any(|(_, visual, _, _)| matches!(visual, Visual::Unit(id) if *id == unit.id))
        {
            let mesh = if unit.character == catalog::FINELLA {
                &assets.cube
            } else if unit.team == Team::Allies {
                &assets.heroine
            } else {
                &assets.enemy
            };
            let material = unit_material(unit, &assets, &selection);
            let entity = spawn_mesh(&mut commands, mesh, material, transform);
            commands.entity(entity).insert(visual);
            let bar = Visual::Health(unit.id);
            let material = if unit.team == Team::Allies {
                &assets.ally_shot
            } else {
                &assets.enemy_shot
            };
            let entity = spawn_mesh(
                &mut commands,
                &assets.cube,
                material,
                visual_transform(&fight, &bar, selection.selected).expect("living unit health"),
            );
            commands.entity(entity).insert(bar);
        }
    }
    for projectile in &fight.projectiles {
        if changed
            || !visuals.iter().any(
                |(_, visual, _, _)| matches!(visual, Visual::Projectile(id) if *id == projectile.id),
            )
        {
            let material = if fight
                .units
                .iter()
                .any(|unit| unit.id == projectile.target && unit.team == Team::Allies)
            {
                &assets.enemy_shot
            } else {
                &assets.ally_shot
            };
            let visual = Visual::Projectile(projectile.id);
            let entity = spawn_mesh(
                &mut commands,
                &assets.projectile,
                material,
                visual_transform(&fight, &visual, selection.selected).expect("active projectile"),
            );
            commands.entity(entity).insert(visual);
        }
    }
}

fn unit_material<'a>(
    unit: &UnitSnapshot,
    assets: &'a SceneAssets,
    view: &ViewState,
) -> &'a Handle<StandardMaterial> {
    if view
        .damage_until
        .get(&unit.id)
        .is_some_and(|until| *until > view.now)
    {
        return &assets.damage_flash;
    }
    if view
        .attack_until
        .get(&unit.id)
        .is_some_and(|until| *until > view.now)
    {
        return &assets.attack_flash;
    }
    match (unit.team, unit.attack) {
        (Team::Allies, _) if unit.character == catalog::FINELLA => &assets.blade,
        (Team::Allies, _) if unit.character == catalog::ATLANTA => &assets.archer,
        (Team::Allies, _) => &assets.violet,
        (Team::Torment, AttackKind::Melee) => &assets.darkness,
        (Team::Torment, AttackKind::Ranged { .. }) => &assets.spite,
    }
}

fn visual_transform(
    fight: &FightSnapshot,
    visual: &Visual,
    selected: Option<UnitId>,
) -> Option<Transform> {
    match visual {
        Visual::Unit(id) | Visual::Health(id) => {
            let unit = fight
                .units
                .iter()
                .find(|unit| unit.id == *id && unit.health > 0)?;
            let position = unit.position?;
            if matches!(visual, Visual::Health(_)) {
                let ratio = unit.health as f32 / unit.max_health as f32;
                return Some(
                    Transform::from_xyz(position.x, 1.4, position.z).with_scale(Vec3::new(
                        0.7 * ratio,
                        0.06,
                        0.06,
                    )),
                );
            }
            let mut transform = Transform::from_xyz(position.x, 0.65, position.z);
            if unit.character == catalog::FINELLA {
                transform.scale = Vec3::new(0.35, 1.0, 0.35);
            }
            if unit.character == catalog::SPITEBOUND {
                transform.scale = Vec3::new(0.8, 1.0, 0.8);
            }
            if selected == Some(*id) && fight.phase == crate::fight::FightPhase::Placement {
                transform.scale *= 1.15;
            }
            if let Some(target) = unit
                .target
                .and_then(|id| fight.units.iter().find(|other| other.id == id))
                .and_then(|other| other.position)
            {
                let direction = Vec3::new(target.x - position.x, 0.0, target.z - position.z);
                if direction.length_squared() > f32::EPSILON {
                    transform.rotation = Quat::from_rotation_y(direction.x.atan2(direction.z));
                }
            }
            Some(transform)
        }
        Visual::Projectile(id) => {
            let projectile = fight
                .projectiles
                .iter()
                .find(|projectile| projectile.id == *id)?;
            Some(Transform::from_xyz(
                projectile.position.x,
                0.75,
                projectile.position.z,
            ))
        }
    }
}

fn build_environment(
    commands: &mut Commands,
    assets: &SceneAssets,
    town_assets: &town_scene::TownAssets,
    scene: SceneKind,
) {
    let ground_size = match scene {
        SceneKind::Dungeon
        | SceneKind::Marketplace
        | SceneKind::Inventory
        | SceneKind::Recruitment
        | SceneKind::Library => 12.0,
        SceneKind::Town => 9.0,
    };
    spawn_mesh(
        commands,
        &assets.cube,
        &assets.stone,
        Transform::from_xyz(0.0, -0.3, 0.0).with_scale(Vec3::new(ground_size, 0.5, ground_size)),
    );
    if scene == SceneKind::Dungeon {
        for row in 0..ARENA_ROWS {
            for column in 0..ARENA_COLUMNS {
                let position = HexSlot { column, row }.center();
                let material = if row >= ALLY_FIRST_ROW {
                    &assets.deployment
                } else {
                    &assets.tile
                };
                spawn_mesh(
                    commands,
                    &assets.hex,
                    material,
                    Transform::from_xyz(position.x, 0.01, position.z)
                        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_6)),
                );
            }
        }
    } else if scene == SceneKind::Town {
        town_scene::build_town(commands, town_assets, &assets.heroine, &assets.violet);
    } else if scene == SceneKind::Marketplace {
        for (index, x) in [-3.2, 0.0, 3.2].into_iter().enumerate() {
            let material = if index == 1 {
                &assets.violet
            } else {
                &assets.shop
            };
            spawn_mesh(
                commands,
                &assets.cube,
                material,
                Transform::from_xyz(x, 1.0, 0.0).with_scale(Vec3::new(2.2, 2.0, 2.0)),
            );
            spawn_mesh(
                commands,
                &assets.roof,
                &assets.tile,
                Transform::from_xyz(x, 2.4, 0.0).with_scale(Vec3::new(3.2, 1.0, 3.2)),
            );
        }
    } else if scene == SceneKind::Inventory {
        for (index, x) in [-2.4, 0.0, 2.4].into_iter().enumerate() {
            let material = if index == 1 {
                &assets.violet
            } else {
                &assets.shop
            };
            spawn_mesh(
                commands,
                &assets.cube,
                material,
                Transform::from_xyz(x, 0.75, 0.0).with_scale(Vec3::new(1.2, 1.5, 1.2)),
            );
        }
    } else if scene == SceneKind::Library {
        for (index, x) in [-3.0, -1.0, 1.0, 3.0].into_iter().enumerate() {
            let material = if index.is_multiple_of(2) {
                &assets.shop
            } else {
                &assets.violet
            };
            spawn_mesh(
                commands,
                &assets.cube,
                material,
                Transform::from_xyz(x, 1.2, -1.2).with_scale(Vec3::new(0.7, 2.4, 2.2)),
            );
        }
    } else {
        spawn_mesh(
            commands,
            &assets.cube,
            &assets.shop,
            Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::new(3.0, 2.0, 3.0)),
        );
        spawn_mesh(
            commands,
            &assets.roof,
            &assets.violet,
            Transform::from_xyz(0.0, 2.4, 0.0).with_scale(Vec3::new(5.0, 1.2, 5.0)),
        );
    }
}

fn spawn_mesh(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    transform: Transform,
) -> Entity {
    commands
        .spawn((
            SceneObject,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            transform,
        ))
        .id()
}
