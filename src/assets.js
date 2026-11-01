// Asset locations shared by the renderer and the bundle recipe.

export const MODEL_DIR = 'assets/castle_objects/Models/GLB format/';

export const MODEL_FILES = {
  wall: 'wall-fortified.glb',
  gate: 'wall-fortified-gate.glb',
  towerBase: 'tower-base.glb',
  tower: 'tower.glb',
  towerEdge: 'tower-edge.glb',
  towerTop: 'tower-top.glb',
  battlement: 'battlement.glb',
  tree: 'tree-large.glb',
  shrub: 'tree-shrub.glb',
  crate: 'detail-crate.glb',
  barrel: 'barrels.glb',
  column: 'column.glb',
  columnDamaged: 'column-damaged.glb',
  buttress: 'wall-detail.glb',
  rubble: 'bricks.glb',
  window: 'wall-fortified-window.glb',

  // Village kit: houses are built from flat timber-framed panes and tiled
  // roofs, the same modules the castle is assembled from.
  paneWall: 'wall-pane-wood.glb',
  paneWallDoor: 'wall-pane-wood-door.glb',
  paneWallPainted: 'wall-pane-painted-wood.glb',
  paneWallPaintedDoor: 'wall-pane-painted-wood-door.glb',
  paneWindow: 'wall-pane-wood-window.glb',
  paneWindowPainted: 'wall-pane-painted-wood-window.glb',
  roof: 'roof.glb',
  roofSide: 'roof-side.glb',
  roofHighSide: 'roof-high-side.glb',
  roofCorner: 'roof-corner.glb',
  roofHighSideCorner: 'roof-high-side-corner.glb',
  woodFloor: 'wood-floor.glb',
  stoneFloor: 'floor.glb',
  fence: 'fence.glb',
  fenceWood: 'fence-wood.glb',
  overhangFence: 'overhang-fence.glb',
  columnWood: 'column-wood.glb',
  ladder: 'ladder.glb',
  dockSide: 'dock-side.glb',
  dockCorner: 'dock-corner.glb',
};

// Authored heroine models, loaded per unit and used instead of the procedural
// silhouette when one exists for a heroine id.
export const HERO_MODEL_DIR = 'assets/models/';

export const HERO_MODEL_FILES = {
  aislinn: 'aislinn.glb',
  finella: 'finella.glb',
  atlanta: 'atlanta.glb',
};

export const GROUND_TEXTURE = 'assets/textures_fantasy/floor_stone.png';
export const PLATFORM_TEXTURE = 'assets/textures_fantasy/floor_stone_pattern.png';
export const DIRT_TEXTURE = 'assets/textures_fantasy/floor_ground_dirt.png';
export const VILLAGE_GROUND_TEXTURE = 'assets/textures_fantasy/floor_ground_grass.png';
export const VILLAGE_PATH_TEXTURE = 'assets/textures_fantasy/floor_ground_dirt.png';
export const VILLAGE_WATER_TEXTURE = 'assets/textures_fantasy/floor_ground_water.png';

export const CASTLE_TEXTURE_DIR = 'assets/castle_objects/Models/GLB format/Textures';
