use bevy::prelude::*;

use super::scene::SceneObject;
use crate::app::AppCommand;
use crate::domain::EncounterId;
use crate::town::TownCommand;

const TOWN_MODEL_PATHS: [&str; 17] = [
    "castle_objects/Models/GLB format/floor.glb",
    "castle_objects/Models/GLB format/wall-pane.glb",
    "castle_objects/Models/GLB format/wall-fortified-door.glb",
    "castle_objects/Models/GLB format/wall-pane-wood.glb",
    "castle_objects/Models/GLB format/wall-pane-wood-door.glb",
    "castle_objects/Models/GLB format/wall-pane-window.glb",
    "castle_objects/Models/GLB format/roof.glb",
    "castle_objects/Models/GLB format/roof-high-side.glb",
    "castle_objects/Models/GLB format/tower-base.glb",
    "castle_objects/Models/GLB format/tower.glb",
    "castle_objects/Models/GLB format/tower-top.glb",
    "castle_objects/Models/GLB format/stairs-stone.glb",
    "castle_objects/Models/GLB format/floor-flat.glb",
    "castle_objects/Models/GLB format/tree-large.glb",
    "castle_objects/Models/GLB format/tree-shrub.glb",
    "castle_objects/Models/GLB format/detail-crate.glb",
    "castle_objects/Models/GLB format/detail-barrel.glb",
];

#[cfg(test)]
const TOWN_TEXTURE_PATHS: [&str; 7] = [
    "castle_objects/Models/GLB format/Textures/cobblestoneAlternative.png",
    "castle_objects/Models/GLB format/Textures/cobblestone.png",
    "castle_objects/Models/GLB format/Textures/planks.png",
    "castle_objects/Models/GLB format/Textures/details.png",
    "castle_objects/Models/GLB format/Textures/roof.png",
    "castle_objects/Models/GLB format/Textures/tree.png",
    "castle_objects/Models/GLB format/Textures/barrel.png",
];

#[derive(Resource)]
pub(super) struct TownAssets {
    floor: Handle<WorldAsset>,
    stone_wall: Handle<WorldAsset>,
    fortified_door: Handle<WorldAsset>,
    timber_wall: Handle<WorldAsset>,
    timber_door: Handle<WorldAsset>,
    window_wall: Handle<WorldAsset>,
    roof: Handle<WorldAsset>,
    high_roof: Handle<WorldAsset>,
    tower_base: Handle<WorldAsset>,
    tower: Handle<WorldAsset>,
    tower_top: Handle<WorldAsset>,
    stone_steps: Handle<WorldAsset>,
    floor_flat: Handle<WorldAsset>,
    tree: Handle<WorldAsset>,
    shrub: Handle<WorldAsset>,
    crates: Handle<WorldAsset>,
    barrel: Handle<WorldAsset>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TownLandmarkId {
    Marketplace,
    RecruitmentHall,
    Library,
    Dungeon,
}

#[derive(Debug)]
pub(super) struct TownLandmark {
    pub(super) id: TownLandmarkId,
    pub(super) center: Vec3,
    pub(super) hitbox_min: Vec3,
    pub(super) hitbox_max: Vec3,
}

pub(super) const TOWN_LANDMARKS: [TownLandmark; 4] = [
    TownLandmark {
        id: TownLandmarkId::Marketplace,
        center: Vec3::new(-2.0, 0.0, -1.0),
        hitbox_min: Vec3::new(-3.52, 0.0, -2.52),
        hitbox_max: Vec3::new(-0.48, 3.05, 0.52),
    },
    TownLandmark {
        id: TownLandmarkId::RecruitmentHall,
        center: Vec3::new(-2.8, 0.0, 2.4),
        hitbox_min: Vec3::new(-4.32, 0.0, 0.88),
        hitbox_max: Vec3::new(-1.28, 3.05, 3.92),
    },
    TownLandmark {
        id: TownLandmarkId::Library,
        center: Vec3::new(2.8, 0.0, 2.4),
        hitbox_min: Vec3::new(1.28, 0.0, 0.88),
        hitbox_max: Vec3::new(4.32, 3.05, 3.92),
    },
    TownLandmark {
        id: TownLandmarkId::Dungeon,
        center: Vec3::new(2.2, 0.0, -2.0),
        hitbox_min: Vec3::new(0.55, 0.0, -3.52),
        hitbox_max: Vec3::new(3.85, 3.05, -0.15),
    },
];

pub(super) fn load_town_assets(asset_server: &AssetServer) -> TownAssets {
    let [
        floor,
        stone_wall,
        fortified_door,
        timber_wall,
        timber_door,
        window_wall,
        roof,
        high_roof,
        tower_base,
        tower,
        tower_top,
        stone_steps,
        floor_flat,
        tree,
        shrub,
        crates,
        barrel,
    ] = TOWN_MODEL_PATHS.map(|path| asset_server.load(GltfAssetLabel::Scene(0).from_asset(path)));
    TownAssets {
        floor,
        stone_wall,
        fortified_door,
        timber_wall,
        timber_door,
        window_wall,
        roof,
        high_roof,
        tower_base,
        tower,
        tower_top,
        stone_steps,
        floor_flat,
        tree,
        shrub,
        crates,
        barrel,
    }
}

pub(super) fn build_town(
    commands: &mut Commands,
    assets: &TownAssets,
    heroine_mesh: &Handle<Mesh>,
    heroine_material: &Handle<StandardMaterial>,
) {
    build_plaza(commands, assets);

    let market = TOWN_LANDMARKS[0].center;
    build_hall(
        commands,
        assets,
        market,
        &assets.timber_wall,
        &assets.timber_door,
        &assets.roof,
    );

    let recruitment = TOWN_LANDMARKS[1].center;
    build_hall(
        commands,
        assets,
        recruitment,
        &assets.stone_wall,
        &assets.timber_door,
        &assets.high_roof,
    );
    build_tower(
        commands,
        assets,
        Vec3::new(recruitment.x + 0.85, 1.0, recruitment.z - 0.5),
        1.0,
    );
    spawn_town_model(
        commands,
        &assets.stone_steps,
        Transform::from_xyz(recruitment.x, 0.0, recruitment.z + 1.25)
            .with_scale(Vec3::new(2.0, 0.35, 1.0)),
    );

    let library = TOWN_LANDMARKS[2].center;
    build_hall(
        commands,
        assets,
        library,
        &assets.window_wall,
        &assets.timber_door,
        &assets.roof,
    );

    build_dungeon_gate(commands, assets, TOWN_LANDMARKS[3].center);
    build_town_dressing(commands, assets, market);

    commands.spawn((
        SceneObject,
        Mesh3d(heroine_mesh.clone()),
        MeshMaterial3d(heroine_material.clone()),
        Transform::from_xyz(0.0, 0.65, 2.0),
    ));
}

fn build_plaza(commands: &mut Commands, assets: &TownAssets) {
    for row in -4..=4 {
        for column in -4..=4 {
            let path = is_path_tile(column, row);
            let model = if path {
                &assets.floor
            } else {
                &assets.floor_flat
            };
            let y = if path { -0.05 } else { -0.04 };
            spawn_town_model(
                commands,
                model,
                Transform::from_xyz(f32::from(column), y, f32::from(row)),
            );
        }
    }
}

fn is_path_tile(column: i8, row: i8) -> bool {
    (row == 0 && (-2..=2).contains(&column))
        || (column == 0 && (0..=3).contains(&row))
        || (row == 3 && (-3..=3).contains(&column))
        || (row == -1 && (0..=2).contains(&column))
}

fn build_town_dressing(commands: &mut Commands, assets: &TownAssets, market: Vec3) {
    for (x, z) in [(-4.0, -4.0), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
        spawn_town_model(commands, &assets.tree, Transform::from_xyz(x, 0.0, z));
    }
    for (x, z) in [(-4.0, 0.0), (4.0, 0.0), (0.0, -4.0), (0.0, 4.0)] {
        spawn_town_model(commands, &assets.shrub, Transform::from_xyz(x, 0.0, z));
    }
    for x_offset in [-1.3, 1.3] {
        spawn_town_model(
            commands,
            &assets.crates,
            Transform::from_xyz(market.x + x_offset, 0.0, market.z + 1.2)
                .with_scale(Vec3::splat(2.5)),
        );
    }
    spawn_town_model(
        commands,
        &assets.barrel,
        Transform::from_xyz(market.x + 1.8, 0.0, market.z - 0.2).with_scale(Vec3::splat(2.0)),
    );
}

fn build_hall(
    commands: &mut Commands,
    assets: &TownAssets,
    center: Vec3,
    wall: &Handle<WorldAsset>,
    door: &Handle<WorldAsset>,
    roof: &Handle<WorldAsset>,
) {
    spawn_town_model(
        commands,
        &assets.floor,
        Transform::from_xyz(center.x, -0.05, center.z).with_scale(Vec3::new(3.0, 1.0, 2.0)),
    );
    for x_offset in [-1.0, 0.0, 1.0] {
        spawn_town_model(
            commands,
            wall,
            Transform::from_xyz(center.x + x_offset, 0.0, center.z - 1.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        );
    }
    for x_offset in [-1.0, 1.0] {
        spawn_town_model(
            commands,
            wall,
            Transform::from_xyz(center.x + x_offset, 0.0, center.z + 1.0),
        );
    }
    spawn_town_model(
        commands,
        door,
        Transform::from_xyz(center.x, 0.0, center.z + 1.0),
    );
    for z_offset in [-0.5, 0.5] {
        spawn_town_model(
            commands,
            wall,
            Transform::from_xyz(center.x - 1.5, 0.0, center.z + z_offset)
                .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
        );
        spawn_town_model(
            commands,
            wall,
            Transform::from_xyz(center.x + 1.5, 0.0, center.z + z_offset)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        );
    }
    spawn_town_model(
        commands,
        roof,
        Transform::from_xyz(center.x, 1.0, center.z).with_scale(Vec3::new(3.0, 1.4, 2.0)),
    );
}

fn build_tower(commands: &mut Commands, assets: &TownAssets, position: Vec3, footprint: f32) {
    spawn_town_model(
        commands,
        &assets.tower_base,
        Transform::from_xyz(position.x, position.y, position.z)
            .with_scale(Vec3::new(footprint, 1.0, footprint)),
    );
    spawn_town_model(
        commands,
        &assets.tower,
        Transform::from_xyz(position.x, position.y + 1.0, position.z)
            .with_scale(Vec3::new(footprint, 1.0, footprint)),
    );
    spawn_town_model(
        commands,
        &assets.tower_top,
        Transform::from_xyz(position.x, position.y + 2.0, position.z)
            .with_scale(Vec3::new(footprint, 1.0, footprint)),
    );
}

fn build_dungeon_gate(commands: &mut Commands, assets: &TownAssets, center: Vec3) {
    spawn_town_model(
        commands,
        &assets.floor,
        Transform::from_xyz(center.x, -0.05, center.z).with_scale(Vec3::new(3.0, 1.0, 2.0)),
    );
    for x_offset in [-1.0, 1.0] {
        spawn_town_model(
            commands,
            &assets.stone_wall,
            Transform::from_xyz(center.x + x_offset, 0.0, center.z + 1.0),
        );
    }
    spawn_town_model(
        commands,
        &assets.fortified_door,
        Transform::from_xyz(center.x, 0.0, center.z + 1.0),
    );
    spawn_town_model(
        commands,
        &assets.high_roof,
        Transform::from_xyz(center.x, 1.0, center.z + 0.5).with_scale(Vec3::new(3.0, 1.4, 1.0)),
    );
    for x_offset in [-1.1, 1.1] {
        build_tower(
            commands,
            assets,
            Vec3::new(center.x + x_offset, 0.0, center.z + 1.3),
            0.9,
        );
    }
    spawn_town_model(
        commands,
        &assets.stone_steps,
        Transform::from_xyz(center.x, 0.0, center.z + 1.3).with_scale(Vec3::new(2.0, 0.35, 1.0)),
    );
}

fn spawn_town_model(
    commands: &mut Commands,
    model: &Handle<WorldAsset>,
    transform: Transform,
) -> Entity {
    commands
        .spawn((SceneObject, WorldAssetRoot(model.clone()), transform))
        .id()
}

pub(super) fn landmark_command(id: TownLandmarkId, highest_unlocked: EncounterId) -> AppCommand {
    match id {
        TownLandmarkId::Marketplace => AppCommand::OpenMarketplace,
        TownLandmarkId::RecruitmentHall => AppCommand::OpenRecruitment,
        TownLandmarkId::Library => AppCommand::OpenLibrary,
        TownLandmarkId::Dungeon => AppCommand::Town(TownCommand::EnterDungeon {
            encounter: highest_unlocked,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn town_landmark_table_has_four_distinct_non_overlapping_targets() {
        let ids: BTreeSet<_> = TOWN_LANDMARKS.iter().map(|landmark| landmark.id).collect();
        assert_eq!(ids.len(), 4);
        assert_eq!(TOWN_LANDMARKS.len(), 4);

        for landmark in TOWN_LANDMARKS {
            assert!(landmark.hitbox_min.cmple(landmark.hitbox_max).all());
            assert!(landmark.hitbox_min.x >= -4.5 && landmark.hitbox_max.x <= 4.5);
            assert!(landmark.hitbox_min.z >= -4.5 && landmark.hitbox_max.z <= 4.5);
        }

        for (index, left) in TOWN_LANDMARKS.iter().enumerate() {
            for right in &TOWN_LANDMARKS[index + 1..] {
                let separated = left.hitbox_max.x < right.hitbox_min.x
                    || right.hitbox_max.x < left.hitbox_min.x
                    || left.hitbox_max.z < right.hitbox_min.z
                    || right.hitbox_max.z < left.hitbox_min.z;
                assert!(
                    separated,
                    "overlapping Town click targets: {left:?} / {right:?}"
                );
            }
        }
    }

    #[test]
    fn town_landmark_command_mapping_preserves_existing_routes() {
        let encounter = EncounterId(3);
        assert!(matches!(
            landmark_command(TownLandmarkId::Marketplace, encounter),
            AppCommand::OpenMarketplace
        ));
        assert!(matches!(
            landmark_command(TownLandmarkId::RecruitmentHall, encounter),
            AppCommand::OpenRecruitment
        ));
        assert!(matches!(
            landmark_command(TownLandmarkId::Library, encounter),
            AppCommand::OpenLibrary
        ));
        assert!(matches!(
            landmark_command(TownLandmarkId::Dungeon, encounter),
            AppCommand::Town(TownCommand::EnterDungeon { encounter: selected })
                if selected == encounter
        ));
    }

    #[test]
    fn paved_paths_reach_each_landmark_from_the_central_square() {
        for column in -2..=2 {
            assert!(is_path_tile(column, 0));
        }
        for row in 0..=3 {
            assert!(is_path_tile(0, row));
        }
        for column in -3..=3 {
            assert!(is_path_tile(column, 3));
        }
        for column in 0..=2 {
            assert!(is_path_tile(column, -1));
        }
        assert!(!is_path_tile(4, 2));
    }

    #[test]
    fn town_asset_catalog_references_bundled_glb_files() {
        for path in TOWN_MODEL_PATHS.into_iter().chain(TOWN_TEXTURE_PATHS) {
            let full_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(path);
            assert!(full_path.is_file(), "missing Town GLB asset: {full_path:?}");
        }
    }
}
