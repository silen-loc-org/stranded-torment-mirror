// Three.js battlefield renderer.
//
// The scene reads plain battle snapshots; it never mutates game state. Units,
// highlights, and effects are disposable visuals keyed by snapshot data.

import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { GROUND_TEXTURE, HERO_MODEL_DIR, HERO_MODEL_FILES, MODEL_DIR, MODEL_FILES, PLATFORM_TEXTURE, VILLAGE_GROUND_TEXTURE, VILLAGE_PATH_TEXTURE, VILLAGE_WATER_TEXTURE } from './assets.js';
import * as hex from './hex.js';

const STATUS_COLORS = {
  ward: 0x7fd7ff,
  poison: 0x8ade6c,
  marked: 0xffb15c,
  rooted: 0xb98a5c,
};

const ATTACK_COLORS = {
  attack: 0xffd27f,
  retaliate: 0xff9a6b,
  cast: 0xa98bff,
  damage: 0xff4d5e,
};

/** Normalised horizontal direction from one point to another. */
function flatDirection(from, to) {
  const dx = to.x - from.x;
  const dz = to.z - from.z;
  const length = Math.hypot(dx, dz) || 1;
  return new THREE.Vector3(dx / length, 0, dz / length);
}

/** Soft white radial falloff, used for glows, shadows and torch sprites. */
function radialTexture(size = 128) {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const context = canvas.getContext('2d');
  const gradient = context.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  gradient.addColorStop(0, 'rgba(255, 255, 255, 0.95)');
  gradient.addColorStop(0.4, 'rgba(255, 255, 255, 0.4)');
  gradient.addColorStop(1, 'rgba(255, 255, 255, 0)');
  context.fillStyle = gradient;
  context.fillRect(0, 0, size, size);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

/** A stylised courtyard panorama used for image-based lighting. */
function environmentTexture() {
  const canvas = document.createElement('canvas');
  canvas.width = 512;
  canvas.height = 256;
  const context = canvas.getContext('2d');

  const sky = context.createLinearGradient(0, 0, 0, 256);
  sky.addColorStop(0, '#121022');
  sky.addColorStop(0.42, '#3a2a4a');
  sky.addColorStop(0.56, '#6b4630');
  sky.addColorStop(1, '#120d12');
  context.fillStyle = sky;
  context.fillRect(0, 0, 512, 256);

  for (const [x, y, radius, color] of [
    [96, 118, 74, 'rgba(255, 148, 70, 0.85)'],
    [408, 104, 96, 'rgba(172, 112, 255, 0.55)'],
    [256, 54, 128, 'rgba(118, 96, 196, 0.28)'],
  ]) {
    const glow = context.createRadialGradient(x, y, 0, x, y, radius);
    glow.addColorStop(0, color);
    glow.addColorStop(1, 'rgba(0, 0, 0, 0)');
    context.fillStyle = glow;
    context.beginPath();
    context.arc(x, y, radius, 0, Math.PI * 2);
    context.fill();
  }

  const texture = new THREE.CanvasTexture(canvas);
  texture.mapping = THREE.EquirectangularReflectionMapping;
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

/** Low-contrast albedo grain for cloth, leather and skin. */
function fabricTexture(size = 128) {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const context = canvas.getContext('2d');
  const image = context.createImageData(size, size);
  let seed = 977;
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  for (let index = 0; index < size * size; index += 1) {
    const value = 226 + random() * 29;
    image.data[index * 4] = value;
    image.data[index * 4 + 1] = value;
    image.data[index * 4 + 2] = value;
    image.data[index * 4 + 3] = 255;
  }
  context.putImageData(image, 0, 0);
  const texture = new THREE.CanvasTexture(canvas);
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.repeat.set(3, 3);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

/** Fine grain used as bump/roughness detail on character materials. */
function surfaceTexture(size = 128) {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const context = canvas.getContext('2d');
  const image = context.createImageData(size, size);
  let seed = 431;
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  for (let index = 0; index < size * size; index += 1) {
    const value = 180 + random() * 75;
    image.data[index * 4] = value;
    image.data[index * 4 + 1] = value;
    image.data[index * 4 + 2] = value;
    image.data[index * 4 + 3] = 255;
  }
  context.putImageData(image, 0, 0);
  const texture = new THREE.CanvasTexture(canvas);
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.repeat.set(2, 2);
  texture.colorSpace = THREE.NoColorSpace;
  return texture;
}

/** A hand-drawn-looking arcane sigil for the centre of the arena. */
function runeTexture(size = 512) {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const context = canvas.getContext('2d');
  context.translate(size / 2, size / 2);
  context.strokeStyle = 'rgba(255, 214, 150, 0.9)';
  context.lineCap = 'round';

  let seed = 19;
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };

  for (const [radius, width] of [[204, 3], [192, 1.4], [150, 1.2], [96, 1]]) {
    context.beginPath();
    context.arc(0, 0, radius, 0, Math.PI * 2);
    context.lineWidth = width;
    context.stroke();
  }

  for (let index = 0; index < 48; index += 1) {
    const angle = (index / 48) * Math.PI * 2;
    const inner = 192;
    const outer = index % 4 === 0 ? 210 : 201;
    context.beginPath();
    context.moveTo(Math.cos(angle) * inner, Math.sin(angle) * inner);
    context.lineTo(Math.cos(angle) * outer, Math.sin(angle) * outer);
    context.lineWidth = index % 4 === 0 ? 2.2 : 1;
    context.stroke();
  }

  for (let index = 0; index < 16; index += 1) {
    const angle = (index / 16) * Math.PI * 2 + 0.07;
    context.save();
    context.translate(Math.cos(angle) * 170, Math.sin(angle) * 170);
    context.rotate(angle + Math.PI / 2);
    context.lineWidth = 1.6;
    context.beginPath();
    const strokes = 2 + Math.floor(random() * 3);
    for (let stroke = 0; stroke < strokes; stroke += 1) {
      context.moveTo((random() - 0.5) * 18, (random() - 0.5) * 22);
      context.lineTo((random() - 0.5) * 18, (random() - 0.5) * 22);
    }
    context.stroke();
    context.restore();
  }

  context.beginPath();
  for (let index = 0; index < 6; index += 1) {
    const angle = (index / 6) * Math.PI * 2 - Math.PI / 2;
    const x = Math.cos(angle) * 74;
    const y = Math.sin(angle) * 74;
    if (index === 0) context.moveTo(x, y);
    else context.lineTo(x, y);
  }
  context.closePath();
  context.lineWidth = 2;
  context.stroke();

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

// The castle kit is modelled at one unit per module, which is as wide as a hex
// column. The ring is built from courses of those modules so the walls stand at
// castle height instead of skirting-board height, while the footprint stays put.
// The field runs left to right, so the walls are wider than they are deep.
const CASTLE_SCALE = 0.5;
const WALL_COURSES = 4; // stacked modules under the parapet: two units of stone
const WALLS_ACROSS = 33; // segments along the long north and south walls; odd, so the gate sits centred
const WALLS_DEEP = 24; // segments along the short east and west walls
const TOWER_SCALE = 1; // corner drums are chunkier than the curtain wall
const TOWER_COURSES = 2; // drum modules above the base before the crown
const GATE_SCALE = 1.5; // gatehouse block; a multiple of the segment so it tiles cleanly
const GATE_TOWER_OFFSET = 2; // from the gate centre to the towers that flank it
const BUTTRESS_SCALE = 1.4; // wall-detail pilaster; stops short of the wall head

// The village is a separate scene behind the menu, so the battle scene stays
// exactly as it is. Its defended wall is the village border; the three
// encounters are anchored to points along it.
const VILLAGE_WALL_Z = -13;
const VILLAGE_WALL_SCALE = 1.3; // one kit module per 1.3 units
const VILLAGE_WALL_COURSES = 2; // stone courses under the battlement walk
const VILLAGE_WALL_ACROSS = 26; // modules along the curtain wall
const VILLAGE_GATE_SCALE = VILLAGE_WALL_SCALE * 2; // gatehouse, two modules wide
const VILLAGE_TOWER_SCALE = 1.5;
const VILLAGE_TOWER_COURSES = 2;
const VILLAGE_TINT = 0xd9b696; // dusk warmth multiplied into the unlit kit textures

export class BattleView {
  constructor(canvas) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap; // PCFSoft was removed in r187
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.12;

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x0a0710);
    this.scene.fog = new THREE.Fog(0x0a0710, 20, 42);

    this.camera = new THREE.PerspectiveCamera(
      50,
      window.innerWidth / window.innerHeight,
      0.1,
      100,
    );
    this.camera.position.set(0, 11.6, 12.8);
    this.camera.lookAt(0, -0.7, 0.5);

    this.time = 0;
    this.cardAt = -Infinity;
    this.serial = -1;
    this.screen = 'menu';
    this.models = {};
    this.heroModels = {};
    this.heroAnimations = {};
    this.unitVisuals = new Map();
    this.highlights = new Map();
    this.effects = [];
    this.projectiles = [];
    this.timers = [];
    this.attackChain = null;
    this.suppressCast = false;
    this.fixtures = [];
    this.dust = null;
    this.embers = null;
    this.rune = null;
    this.platformTexture = null;
    this.glowTexture = radialTexture();
    this.runeTexture = runeTexture();
    this.surfaceTexture = surfaceTexture();
    this.fabricTexture = fabricTexture();
    this.environment = null;
    this.targets = [];
    this.hover = null;
    this.marker = null;
    this.villageScene = null;
    this.villageCamera = null;
    this.villageAnchors = [];
    this.villageLanterns = [];
    this.villageTime = 0;
    this.villageGroundTexture = null;
    this.villagePathTexture = null;
    this.villageWaterTexture = null;
    this.villageWater = null;
    this.raycaster = new THREE.Raycaster();
    this.groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -0.06);

    this.bindResize();
  }

  bindResize() {
    window.addEventListener('resize', () => {
      this.camera.aspect = window.innerWidth / window.innerHeight;
      this.camera.updateProjectionMatrix();
      if (this.villageCamera) {
        this.villageCamera.aspect = window.innerWidth / window.innerHeight;
        this.villageCamera.updateProjectionMatrix();
      }
      this.renderer.setSize(window.innerWidth, window.innerHeight);
    });
  }

  async load() {
    const loader = new GLTFLoader();
    const loaded = await Promise.all(
      Object.entries(MODEL_FILES).map(async ([name, file]) => {
        try {
          const gltf = await loader.loadAsync(encodeURI(MODEL_DIR + file));
          return [name, gltf.scene];
        } catch (error) {
          console.warn(`Could not load model ${file}`, error);
          return [name, null];
        }
      }),
    );
    this.models = Object.fromEntries(loaded);

    const heroes = await Promise.all(
      Object.entries(HERO_MODEL_FILES).map(async ([name, file]) => {
        try {
          const gltf = await loader.loadAsync(encodeURI(HERO_MODEL_DIR + file));
          return [name, gltf.scene, gltf.animations ?? []];
        } catch (error) {
          console.warn(`Could not load heroine model ${file}`, error);
          return [name, null, []];
        }
      }),
    );
    this.heroModels = Object.fromEntries(
      heroes.filter(([, scene]) => scene).map(([name, scene]) => [name, scene]),
    );
    this.heroAnimations = Object.fromEntries(heroes.map(([name, , animations]) => [name, animations]));

    try {
      const texture = await new THREE.TextureLoader().loadAsync(GROUND_TEXTURE);
      texture.wrapS = THREE.RepeatWrapping;
      texture.wrapT = THREE.RepeatWrapping;
      texture.repeat.set(16, 16);
      texture.colorSpace = THREE.SRGBColorSpace;
      this.groundTexture = texture;
    } catch (error) {
      console.warn('Could not load ground texture', error);
      this.groundTexture = null;
    }

    try {
      this.platformTexture = await this.loadTexture(PLATFORM_TEXTURE, 12, 8);
    } catch (error) {
      console.warn('Could not load platform texture', error);
      this.platformTexture = null;
    }

    this.villageGroundTexture = await this.loadOptionalTexture(VILLAGE_GROUND_TEXTURE, 70, 70);
    this.villagePathTexture = await this.loadOptionalTexture(VILLAGE_PATH_TEXTURE, 1, 14);
    this.villageWaterTexture = await this.loadOptionalTexture(VILLAGE_WATER_TEXTURE, 4, 4);

    this.environment = this.buildEnvironment();
    this.buildLighting();
    this.buildArena();
    this.buildVillage();
  }

  async loadOptionalTexture(path, repeatX, repeatY) {
    try {
      return await this.loadTexture(path, repeatX, repeatY);
    } catch (error) {
      console.warn(`Could not load texture ${path}`, error);
      return null;
    }
  }

  buildEnvironment() {
    if (!THREE.PMREMGenerator) return null;
    const generator = new THREE.PMREMGenerator(this.renderer);
    const source = environmentTexture();
    const target = generator.fromEquirectangular(source);
    source.dispose();
    generator.dispose();
    return target.texture;
  }

  async loadTexture(path, repeatX, repeatY) {
    const texture = await new THREE.TextureLoader().loadAsync(path);
    texture.wrapS = THREE.RepeatWrapping;
    texture.wrapT = THREE.RepeatWrapping;
    texture.repeat.set(repeatX, repeatY);
    texture.colorSpace = THREE.SRGBColorSpace;
    return texture;
  }

  buildLighting() {
    this.scene.add(new THREE.HemisphereLight(0x9182c4, 0x1b1119, 1.2));

    const sun = new THREE.DirectionalLight(0xffdcb6, 3.4);
    sun.position.set(5.5, 13, 7.5);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.camera.left = -14;
    sun.shadow.camera.right = 14;
    sun.shadow.camera.top = 14;
    sun.shadow.camera.bottom = -14;
    sun.shadow.camera.near = 1;
    sun.shadow.camera.far = 40;
    sun.shadow.bias = -0.0006;
    this.scene.add(sun);

    const rim = new THREE.PointLight(0x8a4dff, 55, 26, 2);
    rim.position.set(-7, 5, -4);
    this.scene.add(rim);

    const fill = new THREE.DirectionalLight(0x7e74d8, 0.85);
    fill.position.set(-9, 7, -7);
    this.scene.add(fill);

    // A cool edge light separates the Torment from the dark wall behind it.
    const moon = new THREE.DirectionalLight(0x9fb8ff, 0.5);
    moon.position.set(9, 8, -7);
    this.scene.add(moon);

    // Warm/cool character rim from behind the heroine line.
    const characterRim = new THREE.DirectionalLight(0xa9c4ff, 1.15);
    characterRim.position.set(-8, 6, -6);
    this.scene.add(characterRim);
  }

  placeModel(name, x, y, z, rotationY = 0, scale = 1) {
    const model = this.models[name];
    if (!model) return null;
    const clone = model.clone(true);
    clone.position.set(x, y, z);
    clone.rotation.y = rotationY;
    clone.scale.setScalar(scale);
    clone.traverse((object) => {
      if (object.isMesh) {
        object.castShadow = true;
        object.receiveShadow = true;
      }
    });
    this.scene.add(clone);
    return clone;
  }

  /**
   * Places many copies of one kit module in a single instanced draw. The castle
   * ring repeats the same handful of blocks hundreds of times, so batching them
   * keeps the draw calls flat as the walls get taller.
   */
  placeBatch(name, placements, target = this.scene) {
    const model = this.models[name];
    if (!model || placements.length === 0) return;
    model.updateMatrixWorld(true);

    const meshes = [];
    model.traverse((object) => {
      if (object.isMesh) meshes.push(object);
    });

    const position = new THREE.Vector3();
    const rotation = new THREE.Quaternion();
    const euler = new THREE.Euler();
    const scale = new THREE.Vector3();
    const matrix = new THREE.Matrix4();
    for (const mesh of meshes) {
      const batch = new THREE.InstancedMesh(mesh.geometry, mesh.material, placements.length);
      placements.forEach((place, index) => {
        position.set(place.x, place.y, place.z);
        // Yaw first, then tip the piece over; ruins lie where they fell.
        euler.set(place.tiltX ?? 0, place.rotationY ?? 0, place.tiltZ ?? 0, 'YXZ');
        rotation.setFromEuler(euler);
        const size = place.scale ?? 1;
        if (Array.isArray(size)) scale.set(size[0], size[1] ?? size[0], size[2] ?? size[0]);
        else scale.setScalar(size);
        matrix.compose(position, rotation, scale).multiply(mesh.matrixWorld);
        batch.setMatrixAt(index, matrix);
      });
      batch.instanceMatrix.needsUpdate = true;
      batch.castShadow = true;
      batch.receiveShadow = true;
      batch.computeBoundingSphere();
      target.add(batch);
    }
  }

  buildArena() {
    const groundMaterial = new THREE.MeshStandardMaterial({
      color: 0x453a4f,
      map: this.groundTexture,
      roughness: 1,
      metalness: 0,
    });
    const ground = new THREE.Mesh(new THREE.PlaneGeometry(64, 64), groundMaterial);
    ground.rotation.x = -Math.PI / 2;
    ground.position.y = -0.24;
    ground.receiveShadow = true;
    this.scene.add(ground);

    // Segments tile each wall edge exactly. Courses stack the same module over
    // itself so the curtain wall reads as masonry rather than a rim, and the
    // gatehouse takes the centre of the north wall.
    const segment = CASTLE_SCALE;
    const halfWidth = (WALLS_ACROSS * segment) / 2;
    const halfDepth = (WALLS_DEEP * segment) / 2;
    const wallTop = WALL_COURSES * segment;
    const gateHalf = GATE_SCALE / 2;

    const batches = new Map();
    const add = (name, place) => {
      const placements = batches.get(name);
      if (placements) placements.push(place);
      else batches.set(name, [place]);
    };

    for (let course = 0; course < WALL_COURSES; course += 1) {
      const y = course * segment;
      // The top course carries the arrow loops, turned to face the courtyard.
      // They sit clear of the buttresses below them.
      const topCourse = course === WALL_COURSES - 1;
      const loopAcross = 5;
      const loopDeep = 3.25;
      for (let i = 0; i < WALLS_ACROSS; i += 1) {
        const x = -halfWidth + segment / 2 + i * segment;
        // The gatehouse replaces the wall blocks it stands in for.
        if (y < GATE_SCALE && Math.abs(x) < gateHalf - 1e-6) continue;
        const windowed = topCourse && Math.abs(Math.abs(x) - loopAcross) < 1e-6;
        add(windowed ? 'window' : 'wall', {
          x,
          y,
          z: -halfDepth,
          rotationY: windowed ? Math.PI : 0,
          scale: CASTLE_SCALE,
        });
        add(windowed ? 'window' : 'wall', { x, y, z: halfDepth, rotationY: 0, scale: CASTLE_SCALE });
      }
      for (let j = 0; j < WALLS_DEEP; j += 1) {
        const z = -halfDepth + segment / 2 + j * segment;
        const windowed = topCourse && Math.abs(Math.abs(z) - loopDeep) < 1e-6;
        add(windowed ? 'window' : 'wall', {
          x: -halfWidth,
          y,
          z,
          rotationY: windowed ? -Math.PI / 2 : Math.PI / 2,
          scale: CASTLE_SCALE,
        });
        add(windowed ? 'window' : 'wall', {
          x: halfWidth,
          y,
          z,
          rotationY: windowed ? Math.PI / 2 : -Math.PI / 2,
          scale: CASTLE_SCALE,
        });
      }
    }

    // A crenellated parapet caps each wall head along its outer edge, so the
    // merlons stand above the walkway from every angle. The battlement module is
    // a unit wide, so at double the wall scale it spans two segments. A handful
    // of merlons are missing where the wall has weathered: the gaps read as
    // damage and break up the repetition.
    const parapet = CASTLE_SCALE * 2;
    const parapetInset = 0.6 * parapet - segment / 2; // line the lip up with the outer face
    const northGaps = new Set([4, 13]);
    const southGaps = new Set([2, 9]);
    const westGaps = new Set([5, 10]);
    const eastGaps = new Set([3, 8]);
    for (let i = 0; i < WALLS_ACROSS / 2; i += 1) {
      const x = -halfWidth + parapet / 2 + i * parapet;
      if (!northGaps.has(i)) {
        add('battlement', { x, y: wallTop, z: -halfDepth + parapetInset, rotationY: 0, scale: parapet });
      }
      if (!southGaps.has(i)) {
        add('battlement', { x, y: wallTop, z: halfDepth - parapetInset, rotationY: Math.PI, scale: parapet });
      }
    }
    for (let j = 0; j < WALLS_DEEP / 2; j += 1) {
      const z = -halfDepth + parapet / 2 + j * parapet;
      if (!westGaps.has(j)) {
        add('battlement', { x: -halfWidth + parapetInset, y: wallTop, z, rotationY: Math.PI / 2, scale: parapet });
      }
      if (!eastGaps.has(j)) {
        add('battlement', { x: halfWidth - parapetInset, y: wallTop, z, rotationY: -Math.PI / 2, scale: parapet });
      }
    }

    add('gate', { x: 0, y: 0, z: -halfDepth, rotationY: 0, scale: GATE_SCALE });

    // Corner towers and the two that flank the gate are each their own stack: a
    // base course, drum courses, a corbel ring, and the open crenellated crown
    // above the wall head.
    for (const [x, z] of [
      [-halfWidth, -halfDepth],
      [halfWidth, -halfDepth],
      [-halfWidth, halfDepth],
      [halfWidth, halfDepth],
      [-GATE_TOWER_OFFSET, -halfDepth],
      [GATE_TOWER_OFFSET, -halfDepth],
    ]) {
      let y = 0;
      add('towerBase', { x, y, z, rotationY: 0, scale: TOWER_SCALE });
      y += TOWER_SCALE;
      for (let course = 0; course < TOWER_COURSES; course += 1) {
        add('tower', { x, y, z, rotationY: (course % 2) * (Math.PI / 4), scale: TOWER_SCALE });
        y += TOWER_SCALE;
      }
      add('towerEdge', { x, y, z, rotationY: Math.PI / 8, scale: TOWER_SCALE });
      y += 0.4 * TOWER_SCALE;
      add('towerTop', { x, y, z, rotationY: Math.PI / 8, scale: TOWER_SCALE });
    }

    // Buttresses break up the flat curtain and carry the eye up the wall. They
    // stop short of the head, the way a raking buttress does, and skip the
    // gatehouse and the towers.
    for (const x of [-6, -3.6, 3.6, 6]) {
      add('buttress', { x, y: 0, z: -halfDepth + segment / 2, rotationY: Math.PI / 2, scale: BUTTRESS_SCALE });
      add('buttress', { x, y: 0, z: halfDepth - segment / 2, rotationY: -Math.PI / 2, scale: BUTTRESS_SCALE });
    }
    for (const z of [-4.4, -2.2, 2.2, 4.4]) {
      add('buttress', { x: -halfWidth + segment / 2, y: 0, z, rotationY: Math.PI, scale: BUTTRESS_SCALE });
      add('buttress', { x: halfWidth - segment / 2, y: 0, z, rotationY: 0, scale: BUTTRESS_SCALE });
    }

    const platform = new THREE.Mesh(
      new THREE.BoxGeometry(halfWidth * 2 - 0.1, 0.28, halfDepth * 2 - 0.1),
      new THREE.MeshStandardMaterial({
        color: 0x6f6070,
        map: this.platformTexture,
        roughness: 0.94,
        metalness: 0.05,
      }),
    );
    platform.position.y = -0.12;
    platform.receiveShadow = true;
    platform.castShadow = true;
    this.scene.add(platform);

    const tileGeometry = new THREE.CylinderGeometry(hex.TILE_RADIUS, hex.TILE_RADIUS, 0.1, 6);
    const highlightGeometry = new THREE.CylinderGeometry(hex.TILE_RADIUS - 0.03, hex.TILE_RADIUS - 0.03, 0.02, 6);
    const tileTexture = this.groundTexture ? this.groundTexture.clone() : null;
    if (tileTexture) {
      tileTexture.repeat.set(1, 1);
      tileTexture.wrapS = THREE.RepeatWrapping;
      tileTexture.wrapT = THREE.RepeatWrapping;
      tileTexture.needsUpdate = true;
    }
    const zonePalette = {
      enemy: { colors: [0x2c1c33, 0x33203a, 0x271a2f], emissive: 0x2c0b18 },
      neutral: { colors: [0x383041, 0x3f3649, 0x342c3d], emissive: 0x1d1528 },
      ally: { colors: [0x393050, 0x42385d, 0x352c49], emissive: 0x281d49 },
    };
    const tileMaterials = Object.fromEntries(
      Object.entries(zonePalette).map(([zone, palette]) => [
        zone,
        palette.colors.map(
          (color) =>
            new THREE.MeshStandardMaterial({
              color,
              map: tileTexture,
              emissive: palette.emissive,
              emissiveIntensity: 0.38,
              roughness: 0.76,
              metalness: 0.05,
            }),
        ),
      ]),
    );

    for (const cell of hex.allHexes()) {
      const point = hex.center(cell);
      const zone = cell.column <= 2 ? 'ally' : cell.column >= hex.COLUMNS - 3 ? 'enemy' : 'neutral';
      const variant = (cell.column * 3 + cell.row * 5) % 3;
      const tile = new THREE.Mesh(tileGeometry, tileMaterials[zone][variant]);
      tile.position.set(point.x, 0, point.z);
      tile.rotation.y = Math.PI / 6;
      tile.receiveShadow = true;
      this.scene.add(tile);

      const highlight = new THREE.Mesh(
        highlightGeometry,
        new THREE.MeshBasicMaterial({
          color: 0xffffff,
          transparent: true,
          opacity: 0.4,
          depthWrite: false,
        }),
      );
      highlight.position.set(point.x, 0.07, point.z);
      highlight.rotation.y = Math.PI / 6;
      highlight.visible = false;
      highlight.renderOrder = 2;
      this.scene.add(highlight);
      this.highlights.set(hex.key(cell), highlight);
    }

    // A dim gold ward frames the tiles without competing with the move/attack highlights.
    const wardMaterial = new THREE.MeshBasicMaterial({
      color: 0xbf9860,
      transparent: true,
      opacity: 0.22,
      depthWrite: false,
    });
    for (const [x, z, width, depth] of [
      [0, -4.62, 13.9, 0.05],
      [0, 4.62, 13.9, 0.05],
      [-6.95, 0, 0.05, 9.3],
      [6.95, 0, 0.05, 9.3],
    ]) {
      const ward = new THREE.Mesh(new THREE.BoxGeometry(width, 0.012, depth), wardMaterial);
      ward.position.set(x, 0.045, z);
      this.scene.add(ward);
    }

    if (this.runeTexture) {
      const runeMaterial = new THREE.MeshBasicMaterial({
        map: this.runeTexture,
        transparent: true,
        opacity: 0.15,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
        side: THREE.DoubleSide,
      });
      this.rune = new THREE.Mesh(new THREE.PlaneGeometry(8.6, 8.6), runeMaterial);
      this.rune.rotation.x = -Math.PI / 2;
      this.rune.position.set(0, 0.064, 0);
      this.rune.renderOrder = 1;
      this.scene.add(this.rune);
    }

    // Trees stand outside the walls; shrubs and weeds grow through the ruins in
    // the courtyard margin.
    for (const [x, z] of [
      [-halfWidth - 2.4, -halfDepth + 0.6],
      [halfWidth + 2.4, -halfDepth + 0.6],
      [-halfWidth - 2.6, 2.4],
      [halfWidth + 2.6, 2.4],
    ]) {
      this.placeModel('tree', x, 0, z, 0, 0.9);
    }
    for (const [x, z, scale] of [
      [-7.45, 2.65, 0.72],
      [7.5, -2.9, 0.75],
      [-7.5, -2.95, 0.68],
      [7.45, 1.95, 0.66],
      [-6.5, -5.45, 0.55],
      [6.4, -5.5, 0.58],
    ]) {
      this.placeModel('shrub', x, 0, z, 0, scale);
    }

    // The courtyard is a ruin: broken columns, toppled drums and spilled masonry
    // line the walls. Heights vary so the colonnade reads as collapsed rather
    // than planted, and the fallen shafts lie where they dropped.
    for (const [name, x, z, yaw, scale, tiltX = 0] of [
      // East side.
      ['columnDamaged', 7.62, -2.35, 0.35, 1.6],
      ['columnDamaged', 7.7, 0.4, -0.45, 1.15],
      ['columnDamaged', 7.5, 1.5, 0.9, 0.6],
      ['column', 7.5, 2.9, 0.1, 1.25, Math.PI / 2],
      ['column', 7.42, -3.4, 1.2, 0.85, Math.PI / 2],
      ['rubble', 7.35, -1.4, 0.4, 1.6],
      ['rubble', 7.7, 0.95, -0.8, 1.1],
      ['rubble', 7.55, -2.95, 0.9, 0.8],
      // West side.
      ['columnDamaged', -7.62, 2.2, -0.3, 1.45],
      ['columnDamaged', -7.7, 0.5, 0.5, 0.85],
      ['column', -7.6, -2.4, 0.15, 1.35],
      ['column', -7.5, -0.6, -0.15, 1.2, Math.PI / 2],
      ['column', -7.45, 3.3, -1.1, 0.8, Math.PI / 2],
      ['rubble', -7.4, -1.6, -0.5, 1.4],
      ['rubble', -7.7, 1.4, 0.7, 1],
      // Along the north wall, under the weathered gap in the parapet.
      ['columnDamaged', -6.05, -5.4, 0.6, 0.55],
      ['column', 6.15, -5.4, 1.35, 0.8, Math.PI / 2],
      ['rubble', -3.75, -5.45, 0.35, 1.15],
      ['rubble', 6.8, -5.4, -0.25, 0.9],
    ]) {
      // A toppled shaft rests on its own radius instead of sinking into the flags.
      add(name, { x, y: tiltX ? 0.1 * scale : 0, z, rotationY: yaw, tiltX, scale });
    }

    for (const [name, placements] of batches) this.placeBatch(name, placements);

    const brazierSources = [];
    for (const [x, z] of [
      [-7.2, -4.8],
      [7.2, -4.8],
      [-7.2, 4.8],
      [7.2, 4.8],
    ]) {
      this.buildBrazier(x, z);
      brazierSources.push({ x, z, y: 0.82 });
    }
    this.buildEmbers(brazierSources);
    this.buildDust();

    this.placeModel('crate', -5.6, 0, -5.05, 0.4, 0.72);
    this.placeModel('crate', -4.85, 0, -5.12, -0.2, 0.62);
    this.placeModel('barrel', 5.6, 0, -5.05, 0, 0.72);
    this.placeModel('barrel', 4.85, 0, -5.12, 0, 0.62);

    this.marker = new THREE.Mesh(
      new THREE.TorusGeometry(0.42, 0.035, 8, 32),
      new THREE.MeshBasicMaterial({ color: 0xe8c477 }),
    );
    this.marker.rotation.x = -Math.PI / 2;
    this.marker.position.y = 0.15;
    this.marker.visible = false;
    this.scene.add(this.marker);
  }

  // ---------------------------------------------------------------- village

  /**
   * The menu is a place, not a panel: a walled village assembled from the same
   * castle kit as the arena. It lives in its own scene so the battlefield, its
   * lighting and its wall ring are untouched.
   */
  buildVillage() {
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x1a1016);
    scene.fog = new THREE.Fog(0x2b1a1d, 40, 104);
    this.villageScene = scene;

    const camera = new THREE.PerspectiveCamera(
      40,
      window.innerWidth / window.innerHeight,
      0.1,
      220,
    );
    camera.position.set(2.5, 9, 22);
    camera.lookAt(-0.5, 2.2, -6);
    this.villageCamera = camera;

    const root = new THREE.Group();
    scene.add(root);

    this.buildVillageGround(root);
    this.buildVillageLighting(scene);

    const batches = new Map();
    const add = (name, place) => {
      const placements = batches.get(name);
      if (placements) placements.push(place);
      else batches.set(name, [place]);
    };

    this.buildVillageWall(add);
    this.buildVillageHouses(add);
    this.buildVillageProps(add);

    for (const [name, placements] of batches) this.placeVillageBatch(name, placements, root);
    this.buildVillageAnchors(root);
  }

  /** Batches kit modules into instanced draws, warmed to the village dusk. */
  placeVillageBatch(name, placements, target) {
    const model = this.models[name];
    if (!model || placements.length === 0) return;
    model.updateMatrixWorld(true);

    const tint = new THREE.Color(VILLAGE_TINT);
    const meshes = [];
    model.traverse((object) => {
      if (object.isMesh) meshes.push(object);
    });

    const position = new THREE.Vector3();
    const rotation = new THREE.Quaternion();
    const euler = new THREE.Euler();
    const scale = new THREE.Vector3();
    const matrix = new THREE.Matrix4();
    for (const mesh of meshes) {
      const material = mesh.material.clone();
      material.side = THREE.DoubleSide;
      if (material.color) material.color.multiply(tint);
      const batch = new THREE.InstancedMesh(mesh.geometry, material, placements.length);
      placements.forEach((place, index) => {
        position.set(place.x, place.y, place.z);
        euler.set(place.tiltX ?? 0, place.rotationY ?? 0, place.tiltZ ?? 0, 'YXZ');
        rotation.setFromEuler(euler);
        const size = place.scale ?? 1;
        if (Array.isArray(size)) scale.set(size[0], size[1] ?? size[0], size[2] ?? size[0]);
        else scale.setScalar(size);
        matrix.compose(position, rotation, scale).multiply(mesh.matrixWorld);
        batch.setMatrixAt(index, matrix);
      });
      batch.instanceMatrix.needsUpdate = true;
      batch.castShadow = true;
      batch.receiveShadow = true;
      batch.computeBoundingSphere();
      target.add(batch);
    }
  }

  buildVillageGround(root) {
    const groundMaterial = new THREE.MeshStandardMaterial({
      color: 0xbfa87c,
      map: this.villageGroundTexture,
      roughness: 1,
      metalness: 0,
    });
    const ground = new THREE.Mesh(new THREE.PlaneGeometry(400, 400), groundMaterial);
    ground.rotation.x = -Math.PI / 2;
    ground.position.y = -0.06;
    ground.receiveShadow = true;
    root.add(ground);

    // The road runs from the gatehouse through the middle of the village.
    const pathMaterial = new THREE.MeshStandardMaterial({
      color: 0x9f937c,
      map: this.villagePathTexture,
      roughness: 1,
      metalness: 0,
      transparent: true,
      opacity: 0.82,
    });
    const path = new THREE.Mesh(new THREE.PlaneGeometry(4.8, 34), pathMaterial);
    path.rotation.x = -Math.PI / 2;
    path.position.set(0, 0.004, -1);
    path.receiveShadow = true;
    root.add(path);

    if (this.villageWaterTexture) {
      const waterMaterial = new THREE.MeshStandardMaterial({
        color: 0x5c7a78,
        map: this.villageWaterTexture,
        roughness: 0.32,
        metalness: 0.12,
        transparent: true,
        opacity: 0.96,
      });
      const pond = new THREE.Mesh(new THREE.CircleGeometry(3.4, 40), waterMaterial);
      pond.rotation.x = -Math.PI / 2;
      pond.position.set(-14.2, 0.012, 5.4);
      pond.receiveShadow = true;
      root.add(pond);
      this.villageWater = waterMaterial;
    }
  }

  buildVillageLighting(scene) {
    scene.add(new THREE.HemisphereLight(0xffb98a, 0x2a1820, 1.5));
    scene.add(new THREE.AmbientLight(0x593b3a, 0.6));

    const sun = new THREE.DirectionalLight(0xffc58d, 3.2);
    sun.position.set(-16, 20, 14);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.camera.left = -30;
    sun.shadow.camera.right = 30;
    sun.shadow.camera.top = 30;
    sun.shadow.camera.bottom = -24;
    sun.shadow.camera.near = 1;
    sun.shadow.camera.far = 80;
    sun.shadow.bias = -0.0008;
    scene.add(sun);

    // The mist beyond the wall stays cold, so the village edge reads against it.
    const moon = new THREE.DirectionalLight(0x8f9bd8, 0.7);
    moon.position.set(12, 9, -18);
    scene.add(moon);

    // A warm front fill keeps the near street and the house fronts from sinking
    // into the dusk.
    const fill = new THREE.DirectionalLight(0xffb27a, 1.15);
    fill.position.set(7, 12, 20);
    scene.add(fill);

    for (const [x, z, height] of [
      [-2.6, -10.6, 2.9],
      [2.6, -10.6, 2.9],
      [-5.2, -3.4, 2.6],
      [5.4, 0.6, 2.6],
      [-5.4, 6.2, 2.5],
    ]) {
      this.buildVillageLantern(x, z, height);
    }
  }

  buildVillageLantern(x, z, height) {
    const group = new THREE.Group();
    group.position.set(x, 0, z);

    const wood = new THREE.MeshStandardMaterial({ color: 0x543a2a, roughness: 0.9 });
    const post = new THREE.Mesh(new THREE.CylinderGeometry(0.07, 0.1, height, 6), wood);
    post.position.y = height / 2;
    post.castShadow = true;
    group.add(post);

    const arm = new THREE.Mesh(new THREE.BoxGeometry(0.46, 0.08, 0.08), wood);
    arm.position.set(0.23, height - 0.12, 0);
    group.add(arm);

    const glass = new THREE.Mesh(
      new THREE.SphereGeometry(0.15, 10, 8),
      new THREE.MeshBasicMaterial({ color: 0xffd58a }),
    );
    glass.position.set(0.46, height - 0.3, 0);
    group.add(glass);

    const glow = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.glowTexture,
        color: 0xff9a48,
        transparent: true,
        opacity: 0.6,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    glow.position.copy(glass.position);
    glow.scale.set(1.8, 1.8, 1);
    group.add(glow);

    const light = new THREE.PointLight(0xffa050, 16, 10, 2);
    light.position.copy(glass.position);
    group.add(light);

    this.villageScene.add(group);
    this.villageLanterns.push({
      light,
      glow,
      base: 16,
      phase: Math.random() * Math.PI * 2,
    });
  }

  buildVillageWall(add) {
    const segment = VILLAGE_WALL_SCALE;
    const half = (VILLAGE_WALL_ACROSS * segment) / 2;
    const gateHalf = VILLAGE_GATE_SCALE / 2;
    const wallTop = VILLAGE_WALL_COURSES * segment;

    for (let course = 0; course < VILLAGE_WALL_COURSES; course += 1) {
      const y = course * segment;
      for (let i = 0; i < VILLAGE_WALL_ACROSS; i += 1) {
        const x = -half + segment / 2 + i * segment;
        // The gatehouse stands in for the wall blocks it replaces.
        if (y < VILLAGE_GATE_SCALE && Math.abs(x) < gateHalf - 1e-6) continue;
        add('wall', { x, y, z: VILLAGE_WALL_Z, rotationY: 0, scale: segment });
      }
    }

    // Merlons cap the wall head along its outer lip. The gaps are weather.
    const parapet = segment * 2;
    const parapetInset = 0.6 * parapet - segment / 2;
    for (let i = 0; i < VILLAGE_WALL_ACROSS / 2; i += 1) {
      if (i === 5 || i === 9) continue;
      const x = -half + parapet / 2 + i * parapet;
      add('battlement', {
        x,
        y: wallTop,
        z: VILLAGE_WALL_Z + parapetInset,
        rotationY: 0,
        scale: parapet,
      });
    }

    add('gate', { x: 0, y: 0, z: VILLAGE_WALL_Z, rotationY: 0, scale: VILLAGE_GATE_SCALE });

    // Corner towers, and a tower either side of the gate.
    for (const [x, scale] of [
      [-half, VILLAGE_TOWER_SCALE],
      [half, VILLAGE_TOWER_SCALE],
      [-3.4, VILLAGE_TOWER_SCALE * 0.92],
      [3.4, VILLAGE_TOWER_SCALE * 0.92],
    ]) {
      let y = 0;
      add('towerBase', { x, y, z: VILLAGE_WALL_Z, rotationY: 0, scale });
      y += scale;
      for (let course = 0; course < VILLAGE_TOWER_COURSES; course += 1) {
        add('tower', {
          x,
          y,
          z: VILLAGE_WALL_Z,
          rotationY: (course % 2) * (Math.PI / 4),
          scale,
        });
        y += scale;
      }
      add('towerEdge', { x, y, z: VILLAGE_WALL_Z, rotationY: Math.PI / 8, scale });
      y += 0.4 * scale;
      add('towerTop', { x, y, z: VILLAGE_WALL_Z, rotationY: Math.PI / 8, scale });
    }

    // Short return walls close the village at both sides, so the border reads
    // as a defended enclosure rather than a backdrop.
    const returnLength = 4;
    for (let j = 0; j < returnLength; j += 1) {
      const z = VILLAGE_WALL_Z + segment / 2 + j * segment;
      for (let course = 0; course < VILLAGE_WALL_COURSES; course += 1) {
        add('wall', {
          x: -half,
          y: course * segment,
          z,
          rotationY: Math.PI / 2,
          scale: segment,
        });
        add('wall', {
          x: half,
          y: course * segment,
          z,
          rotationY: -Math.PI / 2,
          scale: segment,
        });
      }
      add('battlement', {
        x: -half + parapetInset,
        y: wallTop,
        z,
        rotationY: Math.PI / 2,
        scale: parapet,
      });
      add('battlement', {
        x: half - parapetInset,
        y: wallTop,
        z,
        rotationY: -Math.PI / 2,
        scale: parapet,
      });
    }

    for (const [x, z] of [
      [-half, VILLAGE_WALL_Z + returnLength * segment],
      [half, VILLAGE_WALL_Z + returnLength * segment],
    ]) {
      let y = 0;
      add('towerBase', { x, y, z, rotationY: 0, scale: VILLAGE_TOWER_SCALE * 0.8 });
      y += VILLAGE_TOWER_SCALE * 0.8;
      add('tower', { x, y, z, rotationY: 0, scale: VILLAGE_TOWER_SCALE * 0.8 });
      y += VILLAGE_TOWER_SCALE * 0.8;
      add('towerEdge', { x, y, z, rotationY: Math.PI / 8, scale: VILLAGE_TOWER_SCALE * 0.8 });
      y += 0.32;
      add('towerTop', { x, y, z, rotationY: Math.PI / 8, scale: VILLAGE_TOWER_SCALE * 0.8 });
    }
  }

  buildVillageHouses(add) {
    const houses = [
      { x: -7.8, z: -9.6, width: 4, depth: 3, storeys: 2, yaw: 0.05, painted: false, doorAt: 2 },
      { x: 8.1, z: -9.2, width: 3, depth: 3, storeys: 2, yaw: -0.07, painted: true, doorAt: 0 },
      { x: -8.9, z: -4.1, width: 3, depth: 4, storeys: 2, yaw: -0.04, painted: true, doorAt: 1, leanTo: true },
      { x: 9.0, z: -3.9, width: 4, depth: 3, storeys: 2, yaw: 0.06, painted: false, doorAt: 3 },
      { x: -7.5, z: 2.1, width: 3, depth: 3, storeys: 1, yaw: 0.1, painted: false, doorAt: 1 },
      { x: 7.7, z: 3.3, width: 3, depth: 4, storeys: 2, yaw: -0.09, painted: true, doorAt: 2, leanTo: true },
    ];
    for (const house of houses) this.addVillageHouse(add, house);
  }

  addVillageHouse(add, { x, z, width, depth, storeys, yaw = 0, painted = false, doorAt = 0, leanTo = false }) {
    const cos = Math.cos(yaw);
    const sin = Math.sin(yaw);
    const place = (name, lx, lz, ly, rotationY = 0, scale = 1) => {
      add(name, {
        x: x + lx * cos + lz * sin,
        y: ly,
        z: z - lx * sin + lz * cos,
        rotationY: yaw + rotationY,
        scale,
      });
    };

    for (let i = 0; i < width; i += 1) {
      for (let j = 0; j < depth; j += 1) {
        place(j === depth - 1 ? 'woodFloor' : 'stoneFloor', -width / 2 + 0.5 + i, -depth / 2 + 0.5 + j, 0.02);
      }
    }

    const wall = painted ? 'paneWallPainted' : 'paneWall';
    const door = painted ? 'paneWallPaintedDoor' : 'paneWallDoor';
    const windowPane = painted ? 'paneWindowPainted' : 'paneWindow';

    for (let storey = 0; storey < storeys; storey += 1) {
      for (let i = 0; i < width; i += 1) {
        const lx = -width / 2 + 0.5 + i;
        const isDoor = storey === 0 && i === doorAt;
        const front = isDoor ? door : storey > 0 && i % 3 === 1 ? windowPane : wall;
        place(front, lx, depth / 2, storey);
        place(storey > 0 && i % 2 === 0 ? windowPane : wall, lx, -depth / 2, storey, Math.PI);
      }
      for (let j = 0; j < depth; j += 1) {
        const lz = -depth / 2 + 0.5 + j;
        place(j === 0 && storey > 0 ? windowPane : wall, width / 2, lz, storey, Math.PI / 2);
        place(wall, -width / 2, lz, storey, -Math.PI / 2);
      }
    }

    // Exposed corner posts give each house its timber frame.
    for (const sx of [-1, 1]) {
      for (const sz of [-1, 1]) {
        for (let storey = 0; storey < storeys; storey += 1) {
          place('columnWood', (sx * width) / 2, (sz * depth) / 2, storey);
        }
      }
    }

    // One gabled roof module per depth segment, stretched across the width.
    for (let j = 0; j < depth; j += 1) {
      place('roof', 0, -depth / 2 + 0.5 + j, storeys, 0, [width + 0.9, 1.05, 1]);
    }

    // Some houses lean a shed roof against one wall, over a woodshed and its
    // posts. The high edge tucks under the main eave.
    if (leanTo) {
      place('roofSide', width / 2 + 0.55, 0, storeys - 0.65, Math.PI, [1, 0.9, depth]);
      for (const lz of [-depth / 2 + 0.4, depth / 2 - 0.4]) {
        place('columnWood', width / 2 + 1.0, lz, 0, 0, [1, Math.max(0.5, storeys - 0.55), 1]);
      }
    }

    place('woodFloor', -width / 2 + 0.5 + doorAt, depth / 2 + 0.7, 0.01, 0, [1.5, 1, 1.1]);
    place('barrel', width / 2 + 0.7, depth / 2 + 0.1, 0, 0, 0.8);
    place('crate', -width / 2 - 0.5, depth / 2 + 0.5, 0, 0, 0.9);
  }

  buildVillageProps(add) {
    // Trees crowd the wall outside, and soften the gaps between houses.
    for (const [x, z, scale, yaw] of [
      [-20.5, -15.5, 1.9, 0.4],
      [-13.5, -16.6, 1.5, 1.2],
      [-4.4, -16.2, 1.7, 2.1],
      [5.4, -16.4, 1.4, 0.8],
      [13.8, -16.2, 1.8, 2.6],
      [20.6, -14.8, 1.6, 1.7],
      [-12.6, -7.4, 1.2, 0.3],
      [12.8, -6.8, 1.35, 1.9],
      [-11.8, 0.4, 1.1, 2.2],
      [12.4, 1.1, 1.15, 0.9],
      [-17.6, 7.2, 1.5, 1.4],
      [16.8, 7.8, 1.45, 2.4],
      [-24, -24, 3.0, 0.6],
      [-11, -26, 2.7, 1.8],
      [0, -28, 3.3, 2.4],
      [12, -25, 2.8, 0.9],
      [23, -23, 2.9, 1.5],
    ]) {
      add('tree', { x, y: 0, z, rotationY: yaw, scale });
    }
    for (const [x, z, scale] of [
      [-12.4, -11.8, 0.9],
      [-4.6, -8.2, 0.8],
      [12.3, -11.4, 0.85],
      [4.4, -5.2, 0.7],
      [-12.2, 4.4, 0.75],
      [12.6, 5.2, 0.9],
      [-3.4, 7.6, 0.7],
      [4.8, 8.4, 0.75],
    ]) {
      add('shrub', { x, y: 0, z, rotationY: x, scale });
    }

    // A market stall beside the gate: four posts and a stretched roof module.
    add('columnWood', { x: 3.0, y: 0, z: -7.8, rotationY: 0, scale: 1.15 });
    add('columnWood', { x: 5.0, y: 0, z: -7.8, rotationY: 0, scale: 1.15 });
    add('columnWood', { x: 3.0, y: 0, z: -5.9, rotationY: 0, scale: 1.15 });
    add('columnWood', { x: 5.0, y: 0, z: -5.9, rotationY: 0, scale: 1.15 });
    add('roofHighSide', { x: 4.0, y: 1.18, z: -6.85, rotationY: 0, scale: [2.9, 0.75, 2.5] });
    add('barrel', { x: 3.35, y: 0, z: -6.4, rotationY: 0.3, scale: 0.85 });
    add('barrel', { x: 4.75, y: 0, z: -6.3, rotationY: -0.2, scale: 0.7 });
    add('crate', { x: 4.1, y: 0, z: -7.2, rotationY: 0.5, scale: 1.1 });

    // Street clutter: enough to feel lived in, not enough to block the road.
    add('barrel', { x: -3.4, y: 0, z: 2.6, rotationY: 0.4, scale: 0.9 });
    add('barrel', { x: -3.75, y: 0, z: 3.5, rotationY: -0.3, scale: 0.7 });
    add('crate', { x: 3.3, y: 0, z: 4.6, rotationY: -0.4, scale: 0.95 });
    add('fenceWood', { x: -5.2, y: 0, z: 5.8, rotationY: 0.1, scale: 1.2 });

    // Fenced garden plots at the village edge.
    for (const [x, z, yaw] of [
      [-12.4, 4.6, 0],
      [12.2, 4.4, Math.PI],
    ]) {
      for (let i = 0; i < 4; i += 1) {
        const offset = -1.8 + i * 1.2;
        add('fence', {
          x: x + offset * Math.cos(yaw),
          y: 0.02,
          z: z + offset * Math.sin(yaw),
          rotationY: yaw,
          scale: 1.2,
        });
      }
    }

    // The pond pier: dock modules stepping out from the near bank.
    if (this.villageWater) {
      add('dockSide', { x: -14.2, y: 0, z: 2.9, rotationY: 0, scale: 1.1 });
      add('dockSide', { x: -14.2, y: 0, z: 1.8, rotationY: 0, scale: 1.1 });
      add('dockCorner', { x: -14.2, y: 0, z: 0.7, rotationY: 0, scale: 1.1 });
      add('overhangFence', { x: -13.6, y: 0.55, z: 2.3, rotationY: Math.PI / 2, scale: 1.6 });
    }

    // Ladders and spare timber against the houses.
    add('ladder', { x: -10.9, y: 0, z: -9.4, rotationY: Math.PI / 2, scale: 1.3 });
    add('fenceWood', { x: 11.0, y: 0, z: -8.9, rotationY: 0.2, scale: 1.3 });
  }

  buildVillageAnchors(root) {
    const y = VILLAGE_WALL_COURSES * VILLAGE_WALL_SCALE + 1.1;
    const points = [
      new THREE.Vector3(-9.8, y, VILLAGE_WALL_Z + 0.3),
      new THREE.Vector3(0, VILLAGE_GATE_SCALE + 1.0, VILLAGE_WALL_Z + 0.3),
      new THREE.Vector3(9.8, y, VILLAGE_WALL_Z + 0.3),
    ];
    this.villageAnchors = points;

    for (const point of points) {
      const glow = new THREE.Sprite(
        new THREE.SpriteMaterial({
          map: this.glowTexture,
          color: 0xffcf7d,
          transparent: true,
          opacity: 0.75,
          blending: THREE.AdditiveBlending,
          depthWrite: false,
        }),
      );
      glow.position.copy(point);
      glow.scale.set(1.1, 1.1, 1);
      root.add(glow);
    }
  }

  updateVillage(dt) {
    this.villageTime += dt;
    for (const lantern of this.villageLanterns) {
      const flicker =
        0.84 +
        Math.sin(this.villageTime * 7.3 + lantern.phase) * 0.1 +
        Math.sin(this.villageTime * 19.1 + lantern.phase * 2.7) * 0.05;
      lantern.light.intensity = lantern.base * flicker;
      lantern.glow.material.opacity = 0.34 + flicker * 0.3;
      const scale = 1.5 + flicker * 0.4;
      lantern.glow.scale.set(scale, scale, 1);
    }
    if (this.villageWater?.map) {
      this.villageWater.map.offset.x = this.villageTime * 0.008;
      this.villageWater.map.offset.y = this.villageTime * 0.005;
    }
  }

  /** Screen-space positions of the three wall anchors, in CSS pixels. */
  menuAnchors() {
    if (!this.villageCamera) return [];
    const width = window.innerWidth;
    const height = window.innerHeight;
    return this.villageAnchors.map((anchor) => {
      const projection = anchor.clone().project(this.villageCamera);
      return {
        x: (projection.x * 0.5 + 0.5) * width,
        y: (-projection.y * 0.5 + 0.5) * height,
        visible: projection.z < 1,
      };
    });
  }

  buildBrazier(x, z) {
    const group = new THREE.Group();
    group.position.set(x, 0, z);

    const stone = new THREE.MeshStandardMaterial({ color: 0x453b4a, roughness: 0.92 });
    const iron = new THREE.MeshStandardMaterial({ color: 0x211c26, roughness: 0.52, metalness: 0.55 });

    const base = new THREE.Mesh(new THREE.CylinderGeometry(0.24, 0.34, 0.4, 8), stone);
    base.position.y = 0.2;
    base.castShadow = true;
    base.receiveShadow = true;
    group.add(base);

    const bowl = new THREE.Mesh(new THREE.CylinderGeometry(0.34, 0.2, 0.26, 12), iron);
    bowl.position.y = 0.52;
    bowl.castShadow = true;
    group.add(bowl);

    const coals = new THREE.Mesh(
      new THREE.CircleGeometry(0.27, 14),
      new THREE.MeshBasicMaterial({
        color: 0xff6a2a,
        transparent: true,
        opacity: 0.85,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    coals.rotation.x = -Math.PI / 2;
    coals.position.y = 0.66;
    group.add(coals);

    const flame = new THREE.Group();
    const outer = new THREE.Mesh(
      new THREE.ConeGeometry(0.2, 0.72, 8),
      new THREE.MeshBasicMaterial({
        color: 0xff7a30,
        transparent: true,
        opacity: 0.5,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    outer.position.y = 0.36;
    const inner = new THREE.Mesh(
      new THREE.ConeGeometry(0.1, 0.44, 8),
      new THREE.MeshBasicMaterial({
        color: 0xffe3a0,
        transparent: true,
        opacity: 0.72,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    inner.position.y = 0.3;
    flame.add(outer, inner);
    flame.position.y = 0.64;
    group.add(flame);

    const glow = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.glowTexture,
        color: 0xff8b3d,
        transparent: true,
        opacity: 0.55,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    glow.position.y = 1.0;
    glow.scale.set(1.6, 1.6, 1);
    group.add(glow);

    const light = new THREE.PointLight(0xff8a3a, 24, 8.5, 2);
    light.position.y = 1.15;
    group.add(light);

    this.scene.add(group);
    this.fixtures.push({
      light,
      flame,
      glow,
      baseIntensity: 24,
      phase: Math.random() * Math.PI * 2,
    });
  }

  buildEmbers(sources) {
    const perSource = 14;
    const count = sources.length * perSource;
    const positions = new Float32Array(count * 3);
    const data = [];
    for (let source = 0; source < sources.length; source += 1) {
      for (let index = 0; index < perSource; index += 1) {
        const offset = source * perSource + index;
        data.push({
          baseX: sources[source].x,
          baseZ: sources[source].z,
          baseY: sources[source].y + Math.random() * 0.22,
          angle: Math.random() * Math.PI * 2,
          radius: 0.04 + Math.random() * 0.16,
          speed: 0.18 + Math.random() * 0.26,
          phase: Math.random(),
        });
        positions[offset * 3] = sources[source].x;
        positions[offset * 3 + 1] = sources[source].y;
        positions[offset * 3 + 2] = sources[source].z;
      }
    }

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    const material = new THREE.PointsMaterial({
      color: 0xffa45a,
      size: 0.055,
      map: this.glowTexture,
      transparent: true,
      opacity: 0.85,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      sizeAttenuation: true,
    });
    const points = new THREE.Points(geometry, material);
    points.frustumCulled = false;
    this.scene.add(points);
    this.embers = { points, positions, data };
  }

  buildDust() {
    const count = 160;
    const positions = new Float32Array(count * 3);
    const data = [];
    for (let index = 0; index < count; index += 1) {
      const mote = {
        baseX: (Math.random() - 0.5) * 19,
        baseZ: (Math.random() - 0.5) * 13,
        phase: Math.random(),
        speed: 0.018 + Math.random() * 0.04,
        sway: 0.12 + Math.random() * 0.32,
      };
      data.push(mote);
      positions[index * 3] = mote.baseX;
      positions[index * 3 + 1] = 0.25 + Math.random() * 4.8;
      positions[index * 3 + 2] = mote.baseZ;
    }

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    const material = new THREE.PointsMaterial({
      color: 0xd6c8ff,
      size: 0.05,
      map: this.glowTexture,
      transparent: true,
      opacity: 0.38,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      sizeAttenuation: true,
    });
    const points = new THREE.Points(geometry, material);
    points.frustumCulled = false;
    this.scene.add(points);
    this.dust = { points, positions, data };
  }

  updateAmbient(dt) {
    for (const fixture of this.fixtures) {
      const flicker =
        0.82 +
        Math.sin(this.time * 9.3 + fixture.phase) * 0.12 +
        Math.sin(this.time * 21.7 + fixture.phase * 2.3) * 0.06;
      fixture.light.intensity = fixture.baseIntensity * flicker;
      fixture.flame.scale.set(1 + flicker * 0.12, 1 + flicker * 0.2, 1 + flicker * 0.12);
      fixture.flame.rotation.y += dt * 1.8;
      fixture.glow.material.opacity = 0.24 + flicker * 0.22;
      const glowScale = 1.4 + flicker * 0.35;
      fixture.glow.scale.set(glowScale, glowScale, 1);
    }

    if (this.rune) this.rune.rotation.z = this.time * 0.06;

    if (this.dust) {
      const { positions, data } = this.dust;
      for (let index = 0; index < data.length; index += 1) {
        const mote = data[index];
        const age = (this.time * mote.speed + mote.phase) % 1;
        positions[index * 3] = mote.baseX + Math.sin(this.time * 0.25 + mote.phase * 8) * mote.sway;
        positions[index * 3 + 1] = 0.25 + age * 4.8;
        positions[index * 3 + 2] = mote.baseZ + Math.cos(this.time * 0.21 + mote.phase * 6) * mote.sway;
      }
      this.dust.points.geometry.attributes.position.needsUpdate = true;
    }

    if (this.embers) {
      const { positions, data } = this.embers;
      for (let index = 0; index < data.length; index += 1) {
        const ember = data[index];
        const age = (this.time * ember.speed + ember.phase) % 1;
        const spread = ember.radius * (1 - age * 0.7);
        positions[index * 3] = ember.baseX + Math.cos(ember.angle + age * 5) * spread;
        positions[index * 3 + 1] = ember.baseY + age * 1.5;
        positions[index * 3 + 2] = ember.baseZ + Math.sin(ember.angle + age * 5) * spread;
      }
      this.embers.points.geometry.attributes.position.needsUpdate = true;
    }
  }

  resetBattle(serial) {
    if (serial === this.serial) return;
    this.serial = serial;
    for (const visual of this.unitVisuals.values()) {
      this.disposeObject(visual.group);
    }
    this.unitVisuals.clear();
    for (const effect of this.effects) {
      this.disposeObject(effect.mesh);
    }
    this.effects = [];
    for (const projectile of this.projectiles) {
      this.disposeObject(projectile.group);
    }
    this.projectiles = [];
    this.timers = [];
    this.attackChain = null;
    this.suppressCast = false;
    this.hover = null;
    this.targets = [];
  }

  disposeObject(object) {
    this.scene.remove(object);
    object.traverse((child) => {
      if (child.geometry) child.geometry.dispose();
      if (child.material) {
        const materials = Array.isArray(child.material) ? child.material : [child.material];
        for (const material of materials) {
          if (material.map) material.map.dispose();
          material.dispose();
        }
      }
    });
  }

  addUnitHud(group, unit, barY) {
    const bar = new THREE.Group();
    const back = new THREE.Mesh(
      new THREE.PlaneGeometry(0.88, 0.11),
      new THREE.MeshBasicMaterial({ color: 0x0d0912, transparent: true, opacity: 0.85, depthWrite: false }),
    );
    const fill = new THREE.Mesh(
      new THREE.PlaneGeometry(0.82, 0.06),
      new THREE.MeshBasicMaterial({
        color: unit.team === 'allies' ? 0x74e39b : 0xff5f74,
        transparent: true,
        depthWrite: false,
      }),
    );
    fill.position.z = 0.002;
    bar.add(back, fill);
    bar.position.y = barY;
    bar.renderOrder = 3;
    group.add(bar);

    const statusDots = [];
    Object.entries(STATUS_COLORS).forEach(([status, dotColor], index) => {
      const dot = new THREE.Mesh(
        new THREE.SphereGeometry(0.045, 8, 8),
        new THREE.MeshBasicMaterial({ color: dotColor }),
      );
      dot.position.set(-0.21 + index * 0.14, barY + 0.13, 0);
      dot.visible = false;
      group.add(dot);
      statusDots.push({ status, dot });
    });

    const bodyHeight = Math.max(0.8, barY - 0.35);
    const ward = new THREE.Mesh(
      new THREE.SphereGeometry(bodyHeight * 0.52, 16, 12),
      new THREE.MeshBasicMaterial({
        color: 0x7fd7ff,
        transparent: true,
        opacity: 0.09,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
        side: THREE.DoubleSide,
      }),
    );
    ward.position.y = bodyHeight * 0.52;
    ward.visible = false;
    group.add(ward);

    const wardWire = new THREE.Mesh(
      new THREE.SphereGeometry(bodyHeight * 0.53, 12, 8),
      new THREE.MeshBasicMaterial({
        color: 0x9fe8ff,
        wireframe: true,
        transparent: true,
        opacity: 0.08,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    wardWire.position.y = ward.position.y;
    wardWire.visible = false;
    group.add(wardWire);

    const rooted = new THREE.Group();
    for (let index = 0; index < 6; index += 1) {
      const angle = (index / 6) * Math.PI * 2;
      const root = new THREE.Mesh(
        new THREE.ConeGeometry(0.03, 0.3, 4),
        new THREE.MeshBasicMaterial({ color: 0xb98a5c, transparent: true, opacity: 0.8 }),
      );
      root.position.set(Math.cos(angle) * 0.32, 0.13, Math.sin(angle) * 0.32);
      root.rotation.z = Math.cos(angle) * 0.55;
      root.rotation.x = Math.sin(angle) * 0.55;
      rooted.add(root);
    }
    rooted.visible = false;
    group.add(rooted);

    const poison = new THREE.Mesh(
      new THREE.TorusGeometry(0.38, 0.02, 6, 24),
      new THREE.MeshBasicMaterial({
        color: 0x8ade6c,
        transparent: true,
        opacity: 0.7,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    poison.rotation.x = -Math.PI / 2;
    poison.position.y = 0.1;
    poison.visible = false;
    group.add(poison);

    const marked = new THREE.Mesh(
      new THREE.OctahedronGeometry(0.09, 0),
      new THREE.MeshBasicMaterial({ color: 0xffb15c }),
    );
    marked.position.y = barY + 0.22;
    marked.visible = false;
    group.add(marked);

    const statusFX = { ward, wardWire, rooted, poison, marked, markedBaseY: barY + 0.22 };
    return { bar, fill, statusDots, statusFX };
  }

  buildHeroUnit(unit, source) {
    const group = new THREE.Group();
    const color = new THREE.Color(unit.color);
    group.rotation.y = unit.team === 'allies' ? Math.PI / 2 : -Math.PI / 2;

    // A soft contact shadow grounds the model on the lit tiles.
    const shadow = new THREE.Mesh(
      new THREE.PlaneGeometry(0.95, 0.95),
      new THREE.MeshBasicMaterial({
        map: this.glowTexture,
        color: 0x000000,
        transparent: true,
        opacity: 0.2,
        depthWrite: false,
      }),
    );
    shadow.rotation.x = -Math.PI / 2;
    shadow.position.y = 0.058;
    group.add(shadow);

    // Clone the authored GLB per unit, with independent materials so combat
    // flashes do not light up every other heroine sharing the same model.
    const body = new THREE.Group();
    const model = source.clone(true);
    const flashMaterials = [];
    model.traverse((object) => {
      if (!object.isMesh) return;
      object.castShadow = true;
      object.receiveShadow = true;
      const materials = Array.isArray(object.material) ? object.material : [object.material];
      const clones = materials.map((material) => {
        const clone = material.clone();
        const name = (material.name ?? '').toLowerCase();
        const metal = /steel|gold|bronze|buckle|clasp|band|guard|pommel|chain|mail|metal/.test(name);
        const soft = /skin|hair|robe|cloth|leather|cloak|cowl|tunic|bodice|dress|belt|boot|bracer|feather|sash|wrap/.test(name);
        clone.envMap = this.environment;
        clone.envMapIntensity = (clone.metalness ?? 0) > 0.45 ? 1.5 : 1;
        if (soft || metal) {
          clone.bumpMap = this.surfaceTexture;
          clone.bumpScale = metal ? 0.0015 : 0.006;
          if (soft) {
            clone.roughnessMap = this.surfaceTexture;
            clone.roughness = Math.min(1, (clone.roughness ?? 0.6) * 1.1);
            if (!clone.map) clone.map = this.fabricTexture;
          }
        }

        let result = clone;
        if (clone.isMeshStandardMaterial && (soft || metal)) {
          const physical = new THREE.MeshPhysicalMaterial({
            color: clone.color,
            map: clone.map,
            normalMap: clone.normalMap,
            normalScale: clone.normalScale,
            bumpMap: clone.bumpMap,
            bumpScale: clone.bumpScale,
            roughness: clone.roughness,
            roughnessMap: clone.roughnessMap,
            metalness: clone.metalness,
            metalnessMap: clone.metalnessMap,
            emissive: clone.emissive,
            emissiveMap: clone.emissiveMap,
            emissiveIntensity: clone.emissiveIntensity,
            transparent: clone.transparent,
            opacity: clone.opacity,
            alphaTest: clone.alphaTest,
            alphaMap: clone.alphaMap,
            side: clone.side,
            depthWrite: clone.depthWrite,
            flatShading: clone.flatShading,
            vertexColors: clone.vertexColors,
            envMap: clone.envMap,
            envMapIntensity: clone.envMapIntensity,
          });
          physical.name = clone.name;
          if (soft) {
            physical.sheen = /skin/.test(name) ? 0.25 : 0.7;
            physical.sheenRoughness = 0.72;
            physical.sheenColor = physical.color.clone().lerp(new THREE.Color(0xffffff), 0.4);
          }
          if (metal) {
            physical.clearcoat = 0.16;
            physical.clearcoatRoughness = 0.26;
          }
          result = physical;
        }
        if (result.isMeshStandardMaterial && !result.transparent && !/(eye|iris|sclera|lip)/.test(name)) {
          result.onBeforeCompile = (shader) => {
            shader.fragmentShader = shader.fragmentShader.replace(
              '#include <emissivemap_fragment>',
              `#include <emissivemap_fragment>
               float rim = pow(1.0 - max(dot(normalize(vNormal), normalize(vViewPosition)), 0.0), 2.6);
               totalEmissiveRadiance += vec3(0.18, 0.26, 0.45) * rim * 0.65;`,
            );
          };
        }
        result.needsUpdate = true;
        if (result.emissive) {
          flashMaterials.push({
            material: result,
            baseEmissive: result.emissive.clone(),
            baseIntensity: result.emissiveIntensity,
          });
        }
        return result;
      });
      object.material = Array.isArray(object.material) ? clones : clones[0];
    });
    const clips = this.heroAnimations[unit.character] ?? [];
    const animated = clips.length > 0;
    if (!animated) this.refineHeroProportions(unit.character, model);
    model.scale.set(0.78, 0.87, 0.78);
    const weapon = animated ? null : this.buildWeaponRig(unit.character, model);
    body.add(model);
    group.add(body);

    let mixer = null;
    const actions = {};
    if (animated) {
      mixer = new THREE.AnimationMixer(model);
      for (const clip of clips) actions[clip.name] = mixer.clipAction(clip);
      actions.Idle?.play();
    }

    const ring = new THREE.Mesh(
      new THREE.TorusGeometry(0.37, 0.02, 6, 24),
      new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.6 }),
    );
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = 0.06;
    group.add(ring);

    const height = new THREE.Box3().setFromObject(body).max.y;
    const { bar, fill, statusDots, statusFX } = this.addUnitHud(group, unit, height + 0.2);

    const point = hex.center(unit.hex);
    group.position.set(point.x, 0, point.z);
    this.scene.add(group);

    const visual = {
      group,
      body,
      bodyBaseY: 0,
      material: null,
      flashMaterials,
      fill,
      bar,
      statusDots,
      statusFX,
      baseY: height,
      base: new THREE.Vector3(point.x, 0, point.z),
      target: new THREE.Vector3(point.x, 0, point.z),
      dash: null,
      weapon,
      mixer,
      actions,
      flashUntil: 0,
      flashColor: new THREE.Color(0xffffff),
      deathAt: 0,
    };
    this.unitVisuals.set(unit.id, visual);
    return visual;
  }

  /** Pulls the oversized chibi head toward the neck to read more like a realistic tabletop miniature. */
  refineHeroProportions(character, model) {
    const nodes = new Map();
    model.traverse((object) => {
      if (object.name) nodes.set(object.name, object);
    });

    const neckName = `${character[0].toUpperCase()}${character.slice(1)}_Neck`;
    const neck = nodes.get(neckName);
    const pivotY = neck ? neck.position.y : 1.35;
    const headParts = [];
    model.traverse((object) => {
      if (!object.name) return;
      const name = object.name;
      if (/Neck|Mantle|Quiver|Arrow|Hand|Shoulder|Collar/.test(name)) return;
      if (/(Head|Hair|Brow|Eye|Iris|Sclera|Lip|Chin|Ear|Nose|Bang|Braid|Crown|Antler|Face)/i.test(name)) {
        headParts.push(object);
      }
    });
    if (headParts.length === 0) return;

    model.updateMatrixWorld(true);
    const pivot = new THREE.Group();
    pivot.position.set(0, pivotY, 0);
    model.add(pivot);
    pivot.updateMatrixWorld(true);
    for (const part of headParts) pivot.attach(part);
    pivot.scale.setScalar(0.8);
    pivot.updateMatrixWorld(true);
  }

  /** Re-parents authored weapon meshes onto a grip pivot so attacks can swing them. */
  buildWeaponRig(character, model) {
    const nodes = new Map();
    model.traverse((object) => {
      if (object.name) nodes.set(object.name, object);
    });

    const rig = (prefixes, pivotName, axis, amplitude) => {
      const pivotNode = nodes.get(pivotName);
      if (!pivotNode) return null;
      const parts = [];
      model.traverse((object) => {
        if (!object.name) return;
        if (prefixes.some((prefix) => object.name.startsWith(prefix))) parts.push(object);
      });
      if (parts.length === 0) return null;

      const pivot = new THREE.Group();
      pivot.position.copy(pivotNode.position);
      model.add(pivot);
      for (const part of parts) {
        part.position.sub(pivot.position);
        pivot.add(part);
      }
      return { pivot, rest: pivot.rotation.clone(), axis, amplitude };
    };

    if (character === 'finella') {
      const pivots = [
        rig(['Finella_Leading_Dagger'], 'Finella_Leading_Dagger_Grip', 'y', 0.95),
        rig(['Finella_Reverse_Dagger'], 'Finella_Reverse_Dagger_Grip', 'y', -0.75),
      ].filter(Boolean);
      return pivots.length > 0 ? { pivots, swingAt: -1e9, swingDuration: 0.36 } : null;
    }
    if (character === 'atlanta') {
      const bow = rig(['Atlanta_Bow', 'Atlanta_Recurve_Bow'], 'Atlanta_Bow_Grip', 'z', 0.32);
      return bow ? { pivots: [bow], swingAt: -1e9, swingDuration: 0.45 } : null;
    }
    return null;
  }

  buildUnit(unit) {
    const heroModel = unit.team === 'allies' ? this.heroModels[unit.character] : null;
    if (heroModel) return this.buildHeroUnit(unit, heroModel);

    const group = new THREE.Group();
    const color = new THREE.Color(unit.color);
    group.rotation.y = unit.team === 'allies' ? Math.PI / 2 : -Math.PI / 2;

    // A soft contact shadow grounds the model on the lit tiles.
    const shadow = new THREE.Mesh(
      new THREE.PlaneGeometry(0.95, 0.95),
      new THREE.MeshBasicMaterial({
        map: this.glowTexture,
        color: 0x000000,
        transparent: true,
        opacity: 0.2,
        depthWrite: false,
      }),
    );
    shadow.rotation.x = -Math.PI / 2;
    shadow.position.y = 0.058;
    group.add(shadow);
    const material = unit.team === 'allies'
      ? new THREE.MeshStandardMaterial({
          color,
          roughness: 0.55,
          metalness: 0.12,
          emissive: color.clone().multiplyScalar(0.35),
          emissiveIntensity: 0.35,
        })
      : null;

    let baseY = 0.65;
    let body = null;
    let flashMaterials = null;
    if (unit.team === 'allies') {
      body = new THREE.Mesh(new THREE.CapsuleGeometry(0.21, 0.55, 6, 14), material);
      body.position.y = 0.62;
      body.castShadow = true;
      group.add(body);

      const hat = new THREE.Mesh(
        new THREE.ConeGeometry(0.27, 0.44, 10),
        new THREE.MeshStandardMaterial({
          color: color.clone().multiplyScalar(0.55),
          roughness: 0.8,
        }),
      );
      hat.position.y = 1.13;
      hat.rotation.z = 0.12;
      hat.castShadow = true;
      group.add(hat);

      const orb = new THREE.Mesh(
        new THREE.SphereGeometry(0.07, 10, 10),
        new THREE.MeshBasicMaterial({ color: 0xfff2c4 }),
      );
      orb.position.set(0.28, 0.92, 0.12);
      group.add(orb);

      const ring = new THREE.Mesh(
        new THREE.TorusGeometry(0.32, 0.02, 6, 24),
        new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.6 }),
      );
      ring.rotation.x = -Math.PI / 2;
      ring.position.y = 0.06;
      group.add(ring);
      baseY = 0.9;
    } else {
      const figure = this.buildTormentFigure(unit);
      body = figure.group;
      baseY = figure.height;
      flashMaterials = figure.flashMaterials;
      group.add(body);
    }

    const { bar, fill, statusDots, statusFX } = this.addUnitHud(group, unit, baseY + 0.36);

    const point = hex.center(unit.hex);
    group.position.set(point.x, 0, point.z);
    this.scene.add(group);

    const visual = {
      group,
      body,
      bodyBaseY: body ? body.position.y : 0,
      material,
      flashMaterials,
      baseEmissive: material ? material.emissive.clone() : new THREE.Color(0x000000),
      fill,
      bar,
      statusDots,
      statusFX,
      baseY,
      base: new THREE.Vector3(point.x, 0, point.z),
      target: new THREE.Vector3(point.x, 0, point.z),
      dash: null,
      flashUntil: 0,
      flashColor: new THREE.Color(0xffffff),
      deathAt: 0,
    };
    this.unitVisuals.set(unit.id, visual);
    return visual;
  }

  /** Builds an armoured Torment silhouette from primitives. */
  buildTormentFigure(unit) {
    const group = new THREE.Group();
    const color = new THREE.Color(unit.color);
    const armor = new THREE.MeshStandardMaterial({
      color: color.clone().lerp(new THREE.Color(0xffffff), 0.14),
      roughness: 0.46,
      metalness: 0.4,
      emissive: color.clone().multiplyScalar(0.3),
      emissiveIntensity: 0.45,
    });
    const dark = new THREE.MeshStandardMaterial({
      color: 0x17121c,
      roughness: 0.62,
      metalness: 0.34,
    });
    const trim = new THREE.MeshStandardMaterial({
      color: color.clone().lerp(new THREE.Color(0xffffff), 0.3),
      roughness: 0.34,
      metalness: 0.62,
      emissive: color.clone().multiplyScalar(0.4),
      emissiveIntensity: 0.45,
    });
    armor.envMap = this.environment;
    armor.envMapIntensity = 1.2;
    trim.envMap = this.environment;
    trim.envMapIntensity = 1.5;
    dark.envMap = this.environment;
    dark.envMapIntensity = 0.7;
    const eye = new THREE.MeshBasicMaterial({ color: 0xff5a6a });

    const add = (geometry, material, x, y, z) => {
      const mesh = new THREE.Mesh(geometry, material);
      mesh.position.set(x, y, z);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      group.add(mesh);
      return mesh;
    };

    let height = 1.2;
    if (unit.shape === 'brute') {
      for (const side of [-1, 1]) {
        add(new THREE.CylinderGeometry(0.11, 0.09, 0.5, 6), dark, side * 0.19, 0.25, 0);
        add(new THREE.BoxGeometry(0.22, 0.1, 0.3), dark, side * 0.19, 0.05, 0.06);
      }
      add(new THREE.BoxGeometry(0.64, 0.62, 0.46), armor, 0, 0.78, 0);
      add(new THREE.BoxGeometry(0.5, 0.4, 0.06), trim, 0, 0.82, 0.24);
      for (const side of [-1, 1]) {
        add(new THREE.SphereGeometry(0.21, 10, 8), armor, side * 0.4, 1.0, 0);
        add(new THREE.CylinderGeometry(0.1, 0.09, 0.5, 6), dark, side * 0.47, 0.68, 0.02);
        add(new THREE.SphereGeometry(0.13, 8, 6), trim, side * 0.47, 0.42, 0.05);
      }
      add(new THREE.SphereGeometry(0.17, 10, 8), armor, 0, 1.22, 0);
      for (const side of [-1, 1]) {
        const horn = add(new THREE.ConeGeometry(0.055, 0.32, 6), trim, side * 0.13, 1.42, 0);
        horn.rotation.z = -side * 0.45;
        add(new THREE.SphereGeometry(0.035, 6, 6), eye, side * 0.07, 1.22, 0.15);
      }
      const haft = add(new THREE.CylinderGeometry(0.028, 0.028, 1.15, 5), dark, 0.63, 0.8, 0.06);
      haft.rotation.z = -0.12;
      const axe = add(new THREE.BoxGeometry(0.32, 0.28, 0.1), trim, 0.72, 1.33, 0.06);
      axe.rotation.z = -0.12;
      height = 1.7;
    } else if (unit.shape === 'spire') {
      add(new THREE.ConeGeometry(0.29, 0.98, 8), armor, 0, 0.49, 0);
      for (const side of [-1, 1]) {
        add(new THREE.SphereGeometry(0.09, 8, 6), trim, side * 0.2, 0.82, 0);
      }
      add(new THREE.SphereGeometry(0.115, 8, 6), dark, 0, 1.06, 0.02);
      add(new THREE.ConeGeometry(0.17, 0.42, 8), armor, 0, 1.22, 0);
      for (const side of [-1, 1]) {
        add(new THREE.SphereGeometry(0.022, 6, 6), eye, side * 0.045, 1.07, 0.1);
      }
      const bow = add(new THREE.TorusGeometry(0.3, 0.018, 5, 18, Math.PI), trim, -0.31, 0.85, 0.06);
      bow.rotation.z = -Math.PI / 2;
      bow.rotation.y = 0.15;
      add(new THREE.CylinderGeometry(0.006, 0.006, 0.6, 4), dark, -0.31, 0.85, 0.06);
      const quiver = add(new THREE.CylinderGeometry(0.06, 0.05, 0.32, 6), dark, 0.2, 0.92, -0.15);
      quiver.rotation.z = -0.35;
      height = 1.42;
    } else {
      for (const side of [-1, 1]) {
        add(new THREE.CylinderGeometry(0.06, 0.05, 0.4, 6), dark, side * 0.09, 0.2, 0);
        add(new THREE.BoxGeometry(0.14, 0.08, 0.24), dark, side * 0.09, 0.04, 0.04);
      }
      add(new THREE.CylinderGeometry(0.16, 0.21, 0.5, 8), armor, 0, 0.62, 0);
      add(new THREE.TorusGeometry(0.185, 0.025, 4, 12), trim, 0, 0.4, 0).rotation.x = Math.PI / 2;
      for (const side of [-1, 1]) {
        add(new THREE.SphereGeometry(0.12, 8, 6), trim, side * 0.255, 0.82, 0);
        const arm = add(new THREE.CylinderGeometry(0.045, 0.04, 0.4, 6), dark, side * 0.32, 0.6, 0.03);
        arm.rotation.z = side * 0.18;
      }
      add(new THREE.SphereGeometry(0.13, 10, 8), armor, 0, 0.99, 0);
      add(new THREE.BoxGeometry(0.17, 0.035, 0.03), eye, 0, 1.0, 0.12);
      const shaft = add(new THREE.CylinderGeometry(0.016, 0.016, 1.45, 5), dark, 0.37, 0.8, 0.03);
      shaft.rotation.z = 0.08;
      const tip = add(new THREE.ConeGeometry(0.05, 0.2, 5), trim, 0.43, 1.58, 0.03);
      tip.rotation.z = 0.08;
      height = 1.22;
    }

    const flashMaterials = [
      { material: armor, baseEmissive: armor.emissive.clone(), baseIntensity: 0.35 },
      { material: dark, baseEmissive: dark.emissive.clone(), baseIntensity: 0.35 },
      { material: trim, baseEmissive: trim.emissive.clone(), baseIntensity: 0.45 },
    ];
    return { group, flashMaterials, height };
  }

  setHover(cell) {
    this.hover = cell;
  }

  setTargets(cells) {
    this.targets = cells;
  }

  handleEvent(event) {
    if (event.type === 'line' && event.cells?.length) {
      for (const cell of event.cells) this.spawnBeam(event.from, cell, event.color ?? 0x9fe8ff);
      this.suppressCast = true;
      return;
    }
    if (event.type === 'burst') {
      this.spawnBurst(event.hex, event.radius ?? 1);
      this.suppressCast = true;
      return;
    }
    if (event.type === 'attack' || event.type === 'retaliate') {
      this.suppressCast = false;
      this.animateAttack(event);
      return;
    }
    if (event.type === 'damage') {
      this.handleDamage(event);
      return;
    }
    if (event.type === 'move') {
      this.suppressCast = false;
      if (event.from) this.spawnDustPuff(event.from);
      const visual = this.unitVisuals.get(event.unit);
      if (visual?.actions?.Walk && this.time !== this.cardAt) {
        visual.actions.Idle?.fadeOut(0.06);
        const walk = visual.actions.Walk;
        visual.actionSerial = (visual.actionSerial ?? 0) + 1;
        const serial = visual.actionSerial;
        walk.reset();
        walk.setLoop(THREE.LoopRepeat, Infinity);
        walk.fadeIn(0.06).play();
        this.after(0.5, () => {
          if (visual.actionSerial !== serial) return;
          walk.fadeOut(0.18);
          visual.actions.Idle?.reset().fadeIn(0.18).play();
        });
      }
      return;
    }
    if (event.type === 'death') {
      this.spawnDeath(event.unit);
    }
    this.suppressCast = false;
    const colorByType = {
      heal: 0x7cf0a8,
      death: 0xffffff,
      card: 0xa98bff,
      status: 0x7fd7ff,
    };
    const color = colorByType[event.type];
    if (!color) return;
    const id = event.unit ?? event.target ?? event.attacker;
    this.flashUnit(id, color);
    if (event.type === 'card') {
      this.cardAt = this.time;
      this.playModelAction(this.unitVisuals.get(event.unit), 'Attack');
    }
  }

  flashUnit(id, color, duration = 0.28) {
    const visual = this.unitVisuals.get(id);
    if (!visual) return;
    visual.flashColor.setHex(color);
    visual.flashUntil = this.time + duration;
  }

  /** Run a callback once, `delay` seconds of scene time from now. */
  after(delay, action) {
    this.timers.push({ at: this.time + delay, action });
  }

  playModelAction(visual, name, hold = 0.85) {
    if (!visual?.actions?.[name]) return;
    const action = visual.actions[name];
    visual.actionSerial = (visual.actionSerial ?? 0) + 1;
    const serial = visual.actionSerial;
    for (const [key, other] of Object.entries(visual.actions)) {
      if (key !== name) other.fadeOut(0.08);
    }
    action.reset();
    action.setLoop(THREE.LoopOnce, 1);
    action.clampWhenFinished = true;
    action.fadeIn(0.08).play();
    this.after(action.getClip().duration * hold, () => {
      if (visual.actionSerial !== serial) return;
      action.fadeOut(0.14);
      visual.actions.Idle?.reset().fadeIn(0.14).play();
    });
  }

  animateAttack(event) {
    const attacker = this.unitVisuals.get(event.attacker);
    const target = this.unitVisuals.get(event.target);
    if (!attacker || !target) return;
    this.attackChain = { attacker: event.attacker, target: event.target };

    const color = event.type === 'retaliate' ? ATTACK_COLORS.retaliate : ATTACK_COLORS.attack;
    const from = new THREE.Vector3(attacker.target.x, 0.72, attacker.target.z);
    const to = new THREE.Vector3(target.target.x, 0.72, target.target.z);
    const direction = flatDirection(from, to);
    const ranged = (event.range ?? 1) > 1;

    if (attacker.weapon) {
      attacker.weapon.swingAt = this.time;
      attacker.weapon.swingDuration = ranged ? 0.5 : 0.36;
    }

    this.playModelAction(attacker, 'Attack');

    if (ranged) {
      // Lean back, loose the shot, then hit when the projectile lands.
      attacker.dash = {
        dir: direction.clone().negate(),
        distance: 0.12,
        startedAt: this.time,
        duration: 0.2,
      };
      this.flashUnit(event.attacker, color, 0.2);
      this.spawnProjectile(from, to, color, 0.22, () => {
        this.hitUnit(event.target, from, to, color);
      });
      return;
    }

    // Melee: close the gap, strike at the apex, then step back.
    attacker.dash = {
      dir: direction,
      distance: 0.55,
      startedAt: this.time,
      duration: 0.32,
    };
    this.after(0.15, () => this.hitUnit(event.target, from, to, color, { slash: true }));
  }

  handleDamage(event) {
    const chain = this.attackChain;
    this.attackChain = null;
    if (chain && chain.attacker === event.source && chain.target === event.unit) {
      // The attack animation already stages the flash and impact.
      return;
    }
    if (
      !this.suppressCast &&
      event.source &&
      this.unitVisuals.has(event.source) &&
      this.unitVisuals.has(event.unit)
    ) {
      // A spell or card: send a bolt from the caster to its victim.
      const caster = this.unitVisuals.get(event.source);
      const target = this.unitVisuals.get(event.unit);
      const from = new THREE.Vector3(caster.target.x, 0.72, caster.target.z);
      const to = new THREE.Vector3(target.target.x, 0.72, target.target.z);
      this.flashUnit(event.source, ATTACK_COLORS.cast, 0.24);
      this.spawnProjectile(from, to, ATTACK_COLORS.cast, 0.24, () => {
        this.hitUnit(event.unit, from, to, ATTACK_COLORS.cast);
      });
      return;
    }
    this.flashUnit(event.unit, ATTACK_COLORS.damage);
  }

  hitUnit(id, from, to, color, { slash = false } = {}) {
    const visual = this.unitVisuals.get(id);
    if (!visual) return;
    this.flashUnit(id, color, 0.3);
    this.spawnImpact(new THREE.Vector3(to.x, 0.75, to.z), color);
    if (slash) this.spawnSlash(new THREE.Vector3(to.x, 0.8, to.z), color);
    this.playModelAction(visual, 'Hit', 0.8);
    visual.dash = {
      dir: flatDirection(from, to),
      distance: 0.16,
      startedAt: this.time,
      duration: 0.24,
    };
  }

  spawnProjectile(from, to, color, duration, onArrive) {
    const material = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: 0.95,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const group = new THREE.Group();
    const direction = new THREE.Vector3().subVectors(to, from);
    const distance = direction.length();
    if (distance < 0.01) return;
    direction.normalize();

    const head = new THREE.Mesh(new THREE.SphereGeometry(0.075, 8, 8), material);
    const trail = new THREE.Mesh(new THREE.CylinderGeometry(0.022, 0.01, 0.5, 5), material);
    trail.position.y = -0.28;
    group.add(head, trail);
    group.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction);
    group.position.copy(from);
    this.scene.add(group);

    this.projectiles.push({
      group,
      material,
      from: from.clone(),
      to: to.clone(),
      startedAt: this.time,
      duration,
      arc: Math.min(0.45, distance * 0.08),
      onArrive,
    });
  }

  spawnImpact(point, color) {
    const ringMaterial = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: 0.9,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const ring = new THREE.Mesh(new THREE.RingGeometry(0.07, 0.14, 24), ringMaterial);
    ring.position.copy(point);
    ring.quaternion.copy(this.camera.quaternion);
    this.scene.add(ring);
    this.effects.push({ mesh: ring, material: ringMaterial, life: 0.3, maxLife: 0.3, grow: 2.6 });

    const sparkPositions = new Float32Array(7 * 3);
    for (let index = 0; index < 7; index += 1) {
      const angle = (index / 7) * Math.PI * 2 + Math.random() * 0.4;
      const spread = 0.14 + Math.random() * 0.1;
      sparkPositions[index * 3] = Math.cos(angle) * spread;
      sparkPositions[index * 3 + 1] = (Math.random() - 0.35) * spread;
      sparkPositions[index * 3 + 2] = Math.sin(angle) * spread;
    }
    const sparkGeometry = new THREE.BufferGeometry();
    sparkGeometry.setAttribute('position', new THREE.BufferAttribute(sparkPositions, 3));
    const sparkMaterial = new THREE.PointsMaterial({
      color,
      size: 0.075,
      transparent: true,
      opacity: 0.95,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const sparks = new THREE.Points(sparkGeometry, sparkMaterial);
    sparks.position.copy(point);
    this.scene.add(sparks);
    this.effects.push({ mesh: sparks, material: sparkMaterial, life: 0.32, maxLife: 0.32, grow: 1.8 });
  }

  spawnSlash(point, color) {
    const material = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: 0.95,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const geometry = new THREE.RingGeometry(0.24, 0.38, 20, 1, Math.PI * 0.18, Math.PI * 0.72);
    const mesh = new THREE.Mesh(geometry, material);
    mesh.position.copy(point);
    mesh.quaternion.copy(this.camera.quaternion);
    mesh.rotateZ(-0.45);
    this.scene.add(mesh);
    this.effects.push({ mesh, material, life: 0.22, maxLife: 0.22, grow: 1.5, opacity: 0.95 });
  }

  spawnParticles(point, color, {
    count = 8,
    spread = 0.4,
    size = 0.07,
    life = 0.5,
    rise = 0,
    grow = 1.4,
    opacity = 0.85,
  } = {}) {
    const positions = new Float32Array(count * 3);
    for (let index = 0; index < count; index += 1) {
      const angle = Math.random() * Math.PI * 2;
      const radius = Math.random() * spread;
      positions[index * 3] = Math.cos(angle) * radius;
      positions[index * 3 + 1] = (Math.random() - 0.3) * spread * 0.6;
      positions[index * 3 + 2] = Math.sin(angle) * radius;
    }

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    const material = new THREE.PointsMaterial({
      color,
      size,
      map: this.glowTexture,
      transparent: true,
      opacity,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      sizeAttenuation: true,
    });
    const points = new THREE.Points(geometry, material);
    points.position.copy(point);
    points.frustumCulled = false;
    this.scene.add(points);
    this.effects.push({ mesh: points, material, life, maxLife: life, grow, rise, opacity });
  }

  spawnDustPuff(cell) {
    const point = hex.center(cell);
    this.spawnParticles(new THREE.Vector3(point.x, 0.12, point.z), 0x9b8d9f, {
      count: 7,
      spread: 0.5,
      size: 0.09,
      life: 0.55,
      rise: 0.12,
      grow: 1.1,
      opacity: 0.5,
    });
  }

  spawnDeath(id) {
    const visual = this.unitVisuals.get(id);
    if (!visual) return;
    const point = new THREE.Vector3(visual.target.x, 0.85, visual.target.z);
    this.spawnImpact(point, 0xc9b6ff);
    this.spawnParticles(point, 0xbfa9ff, {
      count: 12,
      spread: 0.55,
      size: 0.07,
      life: 0.9,
      rise: 0.7,
      grow: 1.6,
      opacity: 0.8,
    });

    const wispMaterial = new THREE.SpriteMaterial({
      map: this.glowTexture,
      color: 0xcdbbff,
      transparent: true,
      opacity: 0.8,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const wisp = new THREE.Sprite(wispMaterial);
    wisp.position.copy(point);
    wisp.scale.set(0.7, 0.7, 1);
    this.scene.add(wisp);
    this.effects.push({
      mesh: wisp,
      material: wispMaterial,
      life: 0.9,
      maxLife: 0.9,
      grow: 1.2,
      rise: 0.9,
      opacity: 0.8,
    });
  }

  spawnBeam(from, to, color) {
    if (!from || !to) return;
    const start = hex.center(from);
    const end = hex.center(to);
    const a = new THREE.Vector3(start.x, 0.7, start.z);
    const b = new THREE.Vector3(end.x, 0.7, end.z);
    const direction = b.clone().sub(a);
    const length = direction.length();
    if (length < 0.01) return;
    const material = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: 0.9,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.035, length, 6), material);
    mesh.position.copy(a).add(b).multiplyScalar(0.5);
    mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction.normalize());
    this.scene.add(mesh);
    this.effects.push({ mesh, material, life: 0.4, maxLife: 0.4 });
  }

  spawnBurst(centerHex, radius) {
    const point = hex.center(centerHex);
    const material = new THREE.MeshBasicMaterial({
      color: 0xc7a1ff,
      transparent: true,
      opacity: 0.8,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(new THREE.RingGeometry(0.4, 0.58, 40), material);
    mesh.rotation.x = -Math.PI / 2;
    mesh.position.set(point.x, 0.12, point.z);
    this.scene.add(mesh);
    this.effects.push({ mesh, material, life: 0.5, maxLife: 0.5, grow: 1 + radius * 1.6 });
  }

  update(dt, snapshot, { hover = null } = {}) {
    this.time += dt;
    this.screen = snapshot?.screen ?? 'battle';
    for (let index = this.timers.length - 1; index >= 0; index -= 1) {
      const timer = this.timers[index];
      if (this.time < timer.at) continue;
      this.timers.splice(index, 1);
      timer.action();
    }
    this.updateAmbient(dt);
    if (this.screen === 'menu') {
      this.updateVillage(dt);
      this.marker.visible = false;
      for (const visual of this.unitVisuals.values()) visual.group.visible = false;
      return;
    }
    if (!snapshot?.battle) {
      this.marker.visible = false;
      for (const visual of this.unitVisuals.values()) visual.group.visible = false;
      return;
    }
    const battle = snapshot.battle;
    const alive = new Set();

    for (const unit of battle.units) {
      alive.add(unit.id);
      const visual = this.unitVisuals.get(unit.id) ?? this.buildUnit(unit);
      visual.mixer?.update(dt);
      const point = hex.center(unit.hex);
      visual.target.set(point.x, 0, point.z);
      const factor = Math.min(1, dt * 14);
      visual.base.x += (visual.target.x - visual.base.x) * factor;
      visual.base.z += (visual.target.z - visual.base.z) * factor;

      let dashX = 0;
      let dashZ = 0;
      if (visual.dash) {
        const progress = (this.time - visual.dash.startedAt) / visual.dash.duration;
        if (progress >= 1) {
          visual.dash = null;
        } else {
          const offset = Math.sin(progress * Math.PI) * visual.dash.distance;
          dashX = visual.dash.dir.x * offset;
          dashZ = visual.dash.dir.z * offset;
        }
      }
      visual.group.position.x = visual.base.x + dashX;
      visual.group.position.z = visual.base.z + dashZ;

      if (unit.health <= 0) {
        if (!visual.deathAt) visual.deathAt = this.time;
        const progress = Math.min(1, (this.time - visual.deathAt) / 0.45);
        visual.group.scale.setScalar(1 - progress * 0.9);
        visual.group.position.y = -progress * 0.6;
        if (progress >= 1) visual.group.visible = false;
      } else {
        visual.deathAt = 0;
        visual.group.visible = true;
        visual.group.scale.setScalar(1);
        visual.group.position.y = 0;
        if (visual.body) {
          const breath = Math.sin(this.time * 1.7 + unit.id * 1.3);
          visual.body.position.y = visual.bodyBaseY + breath * 0.025;
          visual.body.rotation.z = Math.sin(this.time * 1.05 + unit.id) * 0.012;
        }
        if (visual.weapon) {
          const weapon = visual.weapon;
          const elapsed = (this.time - weapon.swingAt) / weapon.swingDuration;
          const active = elapsed >= 0 && elapsed <= 1;
          const swing = active ? Math.sin(elapsed * Math.PI) : 0;
          weapon.pivots.forEach((entry, index) => {
            const idle = Math.sin(this.time * 1.5 + index * 1.7 + unit.id) * 0.018;
            entry.pivot.rotation.set(entry.rest.x, entry.rest.y, entry.rest.z);
            if (entry.axis === 'y') entry.pivot.rotation.y += swing * entry.amplitude + idle;
            else entry.pivot.rotation.z += swing * entry.amplitude + idle;
          });
        }
      }

      const ratio = Math.max(0, unit.health / unit.maxHealth);
      visual.fill.scale.x = Math.max(0.001, ratio);
      visual.fill.position.x = -0.41 * (1 - ratio);
      visual.bar.quaternion
        .copy(visual.group.quaternion)
        .invert()
        .multiply(this.camera.quaternion);

      for (const { status, dot } of visual.statusDots) {
        if (status === 'ward') dot.visible = unit.wardRounds > 0;
        else if (status === 'poison') dot.visible = unit.poisonRounds > 0;
        else if (status === 'marked') dot.visible = unit.markedRounds > 0;
        else if (status === 'rooted') dot.visible = unit.rooted > 0;
      }

      if (visual.statusFX) {
        const fx = visual.statusFX;
        const warded = unit.wardRounds > 0;
        fx.ward.visible = warded;
        fx.wardWire.visible = warded;
        if (warded) {
          const pulse = 1 + Math.sin(this.time * 2.2 + unit.id) * 0.015;
          fx.ward.scale.setScalar(pulse);
          fx.wardWire.scale.setScalar(pulse);
          fx.ward.material.opacity = 0.07 + Math.sin(this.time * 2 + unit.id) * 0.02;
        }
        fx.rooted.visible = unit.rooted > 0;
        if (unit.rooted > 0) fx.rooted.rotation.y += dt * 0.6;
        fx.poison.visible = unit.poisonRounds > 0;
        if (unit.poisonRounds > 0) {
          fx.poison.rotation.z += dt * 1.2;
          fx.poison.scale.setScalar(1 + Math.sin(this.time * 3 + unit.id) * 0.08);
        }
        fx.marked.visible = unit.markedRounds > 0;
        if (unit.markedRounds > 0) {
          fx.marked.rotation.y += dt * 2.4;
          fx.marked.position.y = fx.markedBaseY + Math.sin(this.time * 2.6 + unit.id) * 0.05;
        }
      }

      if (visual.flashMaterials) {
        const flashing = visual.flashUntil > this.time;
        for (const entry of visual.flashMaterials) {
          if (flashing) {
            entry.material.emissive.copy(visual.flashColor);
            entry.material.emissiveIntensity = 1.5;
          } else {
            entry.material.emissive.copy(entry.baseEmissive);
            entry.material.emissiveIntensity = entry.baseIntensity;
          }
        }
      } else if (visual.flashUntil > this.time) {
        visual.material.emissive.copy(visual.flashColor);
        visual.material.emissiveIntensity = 1.6;
      } else {
        visual.material.emissive.copy(visual.baseEmissive);
        visual.material.emissiveIntensity = 0.35;
      }
    }

    for (const [id, visual] of this.unitVisuals) {
      if (!alive.has(id)) {
        this.scene.remove(visual.group);
        if (visual.flashMaterials) {
          for (const entry of visual.flashMaterials) entry.material.dispose();
        } else {
          visual.material.dispose();
        }
        this.unitVisuals.delete(id);
      }
    }

    const currentUnit = battle.units.find((unit) => unit.id === battle.current);
    if (currentUnit) {
      const point = hex.center(currentUnit.hex);
      this.marker.position.x = point.x;
      this.marker.position.z = point.z;
      this.marker.rotation.z = this.time * 0.8;
      this.marker.visible = true;
    } else {
      this.marker.visible = false;
    }

    const reachable = new Set(battle.reachable.map(hex.key));
    const attackableHexes = new Set(
      battle.units
        .filter((unit) => battle.attackable.includes(unit.id))
        .map((unit) => hex.key(unit.hex)),
    );
    const targetSet = new Set(this.targets.map(hex.key));
    const currentKey = currentUnit ? hex.key(currentUnit.hex) : null;
    const hoverKey = hover ? hex.key(hover) : null;

    for (const [key, mesh] of this.highlights) {
      let color = null;
      let opacity = 0.4;
      if (key === hoverKey) {
        color = 0xffe7a3;
        opacity = 0.6;
      } else if (targetSet.has(key)) {
        color = 0x8fe0ff;
        opacity = 0.55;
      } else if (reachable.has(key)) {
        color = 0x6fe08f;
        opacity = 0.4;
      } else if (attackableHexes.has(key)) {
        color = 0xff6b7a;
        opacity = 0.55;
      } else if (key === currentKey) {
        color = 0xd9b566;
        opacity = 0.3;
      }
      mesh.visible = color !== null;
      if (color !== null) {
        mesh.material.color.setHex(color);
        mesh.material.opacity = opacity;
      }
    }

    for (let index = this.effects.length - 1; index >= 0; index -= 1) {
      const effect = this.effects[index];
      effect.life -= dt;
      if (effect.life <= 0) {
        this.scene.remove(effect.mesh);
        if (effect.mesh.geometry) effect.mesh.geometry.dispose();
        effect.material.dispose();
        this.effects.splice(index, 1);
        continue;
      }
      const progress = 1 - effect.life / effect.maxLife;
      effect.material.opacity = (effect.opacity ?? 0.9) * (1 - progress);
      if (effect.rise) effect.mesh.position.y += effect.rise * dt;
      if (effect.grow) effect.mesh.scale.setScalar(1 + progress * effect.grow);
    }

    for (let index = this.projectiles.length - 1; index >= 0; index -= 1) {
      const projectile = this.projectiles[index];
      const progress = Math.min(1, (this.time - projectile.startedAt) / projectile.duration);
      projectile.group.position.lerpVectors(projectile.from, projectile.to, progress);
      projectile.group.position.y += Math.sin(progress * Math.PI) * projectile.arc;
      if (progress < 1) continue;
      this.scene.remove(projectile.group);
      projectile.group.traverse((child) => {
        if (child.geometry) child.geometry.dispose();
      });
      projectile.material.dispose();
      this.projectiles.splice(index, 1);
      projectile.onArrive?.();
    }
  }

  project(cell, height = 1.15) {
    const point = hex.center(cell);
    const vector = new THREE.Vector3(point.x, height, point.z).project(this.camera);
    return {
      x: (vector.x * 0.5 + 0.5) * window.innerWidth,
      y: (-vector.y * 0.5 + 0.5) * window.innerHeight,
      visible: vector.z < 1,
    };
  }

  pickHex(clientX, clientY) {
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    this.raycaster.setFromCamera(ndc, this.camera);
    const point = new THREE.Vector3();
    if (!this.raycaster.ray.intersectPlane(this.groundPlane, point)) return null;
    return hex.hexFromPoint(point.x, point.z);
  }

  render() {
    if (this.screen === 'menu' && this.villageScene) {
      this.renderer.render(this.villageScene, this.villageCamera);
      return;
    }
    this.renderer.render(this.scene, this.camera);
  }
}

export function createView(canvas) {
  return new BattleView(canvas);
}
