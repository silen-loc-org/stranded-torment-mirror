// Three.js battlefield renderer.
//
// The scene reads plain battle snapshots; it never mutates game state. Units,
// highlights, and effects are disposable visuals keyed by snapshot data.

import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { GROUND_TEXTURE, HERO_MODEL_DIR, HERO_MODEL_FILES, MODEL_DIR, MODEL_FILES } from './assets.js';
import * as hex from './hex.js';

const TILE_COLORS = {
  enemy: 0x2c1c33,
  neutral: 0x383041,
  ally: 0x393050,
};

const STATUS_COLORS = {
  ward: 0x7fd7ff,
  poison: 0x8ade6c,
  marked: 0xffb15c,
  rooted: 0xb98a5c,
};

// The castle kit is modelled at one unit per module, which is as wide as a hex
// column. Scale it down so the walls read as a wall around the field rather than
// a rim on top of it, and give the courtyard room to breathe.
const CASTLE_SCALE = 0.8;
const WALLS_ACROSS = 19; // segments along the north and south walls; odd, so the gate sits centred
const WALLS_DEEP = 17; // segments along the east and west walls

export class BattleView {
  constructor(canvas) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap; // PCFSoft was removed in r187
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.05;

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x0a0710);
    this.scene.fog = new THREE.Fog(0x0a0710, 20, 42);

    this.camera = new THREE.PerspectiveCamera(
      45,
      window.innerWidth / window.innerHeight,
      0.1,
      100,
    );
    this.camera.position.set(0, 15.2, 17.4);
    this.camera.lookAt(0, -1.0, 2.6);

    this.time = 0;
    this.serial = -1;
    this.models = {};
    this.heroModels = {};
    this.unitVisuals = new Map();
    this.highlights = new Map();
    this.effects = [];
    this.targets = [];
    this.hover = null;
    this.marker = null;
    this.raycaster = new THREE.Raycaster();
    this.groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -0.06);

    this.bindResize();
  }

  bindResize() {
    window.addEventListener('resize', () => {
      this.camera.aspect = window.innerWidth / window.innerHeight;
      this.camera.updateProjectionMatrix();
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
          return [name, gltf.scene];
        } catch (error) {
          console.warn(`Could not load heroine model ${file}`, error);
          return [name, null];
        }
      }),
    );
    this.heroModels = Object.fromEntries(heroes.filter(([, scene]) => scene));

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

    this.buildLighting();
    this.buildArena();
  }

  buildLighting() {
    this.scene.add(new THREE.HemisphereLight(0x9182c4, 0x1b1119, 1.5));

    const sun = new THREE.DirectionalLight(0xffdcb6, 2.8);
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

    const torch = new THREE.PointLight(0xff9a4d, 22, 11, 2);
    torch.position.set(1.3, 2.4, -4.8);
    this.scene.add(torch);
    const torch2 = torch.clone();
    torch2.position.set(-1.3, 2.4, -4.8);
    this.scene.add(torch2);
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

    const segment = CASTLE_SCALE;
    const halfWidth = (WALLS_ACROSS * segment) / 2;
    const halfDepth = (WALLS_DEEP * segment) / 2;

    const platform = new THREE.Mesh(
      new THREE.BoxGeometry(halfWidth * 2 - 0.1, 0.28, halfDepth * 2 - 0.1),
      new THREE.MeshStandardMaterial({ color: 0x2a2233, roughness: 0.92, metalness: 0.06 }),
    );
    platform.position.y = -0.12;
    platform.receiveShadow = true;
    platform.castShadow = true;
    this.scene.add(platform);

    const tileGeometry = new THREE.CylinderGeometry(hex.TILE_RADIUS, hex.TILE_RADIUS, 0.1, 6);
    const highlightGeometry = new THREE.CylinderGeometry(hex.TILE_RADIUS - 0.03, hex.TILE_RADIUS - 0.03, 0.02, 6);
    const tileMaterials = {
      enemy: new THREE.MeshStandardMaterial({ color: TILE_COLORS.enemy, roughness: 0.85 }),
      neutral: new THREE.MeshStandardMaterial({ color: TILE_COLORS.neutral, roughness: 0.85 }),
      ally: new THREE.MeshStandardMaterial({ color: TILE_COLORS.ally, roughness: 0.85 }),
    };

    for (const cell of hex.allHexes()) {
      const point = hex.center(cell);
      const zone = cell.row <= 1 ? 'enemy' : cell.row >= 7 ? 'ally' : 'neutral';
      const tile = new THREE.Mesh(tileGeometry, tileMaterials[zone]);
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

    // Segments tile each wall edge exactly; the gate takes the centre of the north wall.
    for (let i = 0; i < WALLS_ACROSS; i += 1) {
      const x = -halfWidth + segment / 2 + i * segment;
      const northPiece = i === (WALLS_ACROSS - 1) / 2 ? 'gate' : 'wall';
      this.placeModel(northPiece, x, 0, -halfDepth, 0, CASTLE_SCALE);
      this.placeModel('wall', x, 0, halfDepth, 0, CASTLE_SCALE);
    }
    for (let j = 0; j < WALLS_DEEP; j += 1) {
      const z = -halfDepth + segment / 2 + j * segment;
      this.placeModel('wall', -halfWidth, 0, z, Math.PI / 2, CASTLE_SCALE);
      this.placeModel('wall', halfWidth, 0, z, -Math.PI / 2, CASTLE_SCALE);
    }

    for (const [x, z] of [
      [-halfWidth, -halfDepth],
      [halfWidth, -halfDepth],
      [-halfWidth, halfDepth],
      [halfWidth, halfDepth],
    ]) {
      this.placeModel('towerBase', x, 0, z, 0, CASTLE_SCALE);
      this.placeModel('tower', x, CASTLE_SCALE, z, 0, CASTLE_SCALE);
      this.placeModel('towerTop', x, CASTLE_SCALE * 2, z, 0, CASTLE_SCALE);
    }

    // Trees stand outside the walls; shrubs and props sit in the courtyard margin.
    for (const [x, z] of [
      [-halfWidth - 2.4, -halfDepth + 0.6],
      [halfWidth + 2.4, -halfDepth + 0.6],
      [-halfWidth - 2.6, 2.4],
      [halfWidth + 2.6, 2.4],
    ]) {
      this.placeModel('tree', x, 0, z, 0, 0.9);
    }
    for (const [x, z] of [
      [-6.4, -1.5],
      [6.4, -1.5],
      [-6.2, 3.9],
      [6.2, 3.9],
    ]) {
      this.placeModel('shrub', x, 0, z, 0, 0.8);
    }

    this.placeModel('crate', -6.1, 0, 5.4, 0.4, 0.8);
    this.placeModel('crate', -5.6, 0, 5.9, -0.2, 0.7);
    this.placeModel('barrel', 6.1, 0, 5.2, 0, 0.8);
    this.placeModel('barrel', 5.7, 0, 5.8, 0, 0.7);

    this.marker = new THREE.Mesh(
      new THREE.TorusGeometry(0.42, 0.035, 8, 32),
      new THREE.MeshBasicMaterial({ color: 0xe8c477 }),
    );
    this.marker.rotation.x = -Math.PI / 2;
    this.marker.position.y = 0.15;
    this.marker.visible = false;
    this.scene.add(this.marker);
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

    return { bar, fill, statusDots };
  }

  buildHeroUnit(unit, source) {
    const group = new THREE.Group();
    const color = new THREE.Color(unit.color);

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
        if (clone.emissive) {
          flashMaterials.push({
            material: clone,
            baseEmissive: clone.emissive.clone(),
            baseIntensity: clone.emissiveIntensity,
          });
        }
        return clone;
      });
      object.material = Array.isArray(object.material) ? clones : clones[0];
    });
    model.scale.setScalar(0.78);
    body.add(model);
    group.add(body);

    const ring = new THREE.Mesh(
      new THREE.TorusGeometry(0.37, 0.02, 6, 24),
      new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.6 }),
    );
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = 0.06;
    group.add(ring);

    const height = new THREE.Box3().setFromObject(body).max.y;
    const { bar, fill, statusDots } = this.addUnitHud(group, unit, height + 0.2);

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
      baseY: height,
      target: new THREE.Vector3(point.x, 0, point.z),
      flashUntil: 0,
      flashColor: new THREE.Color(0xffffff),
      deathAt: 0,
    };
    this.unitVisuals.set(unit.id, visual);
    return visual;
  }

  buildUnit(unit) {
    const heroModel = unit.team === 'allies' ? this.heroModels[unit.character] : null;
    if (heroModel) return this.buildHeroUnit(unit, heroModel);

    const group = new THREE.Group();
    const color = new THREE.Color(unit.color);
    const material = new THREE.MeshStandardMaterial({
      color,
      roughness: 0.55,
      metalness: 0.12,
      emissive: color.clone().multiplyScalar(0.35),
      emissiveIntensity: 0.35,
    });

    let baseY = 0.65;
    let body = null;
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
      const kind = unit.shape;
      if (kind === 'brute') {
        body = new THREE.Mesh(new THREE.BoxGeometry(0.7, 0.95, 0.62), material);
        body.position.y = 0.5;
        body.castShadow = true;
        group.add(body);
        const head = new THREE.Mesh(new THREE.ConeGeometry(0.36, 0.58, 6), material);
        head.position.y = 1.24;
        head.castShadow = true;
        group.add(head);
        for (const side of [-1, 1]) {
          const shoulder = new THREE.Mesh(
            new THREE.BoxGeometry(0.3, 0.32, 0.38),
            material,
          );
          shoulder.position.set(side * 0.46, 0.88, 0);
          shoulder.castShadow = true;
          group.add(shoulder);
          const eye = new THREE.Mesh(
            new THREE.SphereGeometry(0.055, 8, 8),
            new THREE.MeshBasicMaterial({ color: 0xff4466 }),
          );
          eye.position.set(side * 0.11, 1.16, 0.3);
          group.add(eye);
        }
        baseY = 1.5;
      } else if (kind === 'spire') {
        body = new THREE.Mesh(new THREE.ConeGeometry(0.22, 1.7, 6), material);
        body.position.y = 0.86;
        body.castShadow = true;
        group.add(body);
        const eye = new THREE.Mesh(
          new THREE.SphereGeometry(0.08, 10, 10),
          new THREE.MeshBasicMaterial({ color: 0xff5577 }),
        );
        eye.position.set(0, 1.05, 0.16);
        group.add(eye);
        baseY = 1.55;
      } else {
        body = new THREE.Mesh(new THREE.ConeGeometry(0.28, 1.42, 6), material);
        body.position.y = 0.72;
        body.castShadow = true;
        group.add(body);
        const eye = new THREE.Mesh(
          new THREE.SphereGeometry(0.065, 10, 10),
          new THREE.MeshBasicMaterial({ color: 0xff4466 }),
        );
        eye.position.set(0, 0.98, 0.18);
        group.add(eye);
        baseY = 1.4;
      }
    }

    const { bar, fill, statusDots } = this.addUnitHud(group, unit, baseY + 0.5);

    const point = hex.center(unit.hex);
    group.position.set(point.x, 0, point.z);
    this.scene.add(group);

    const visual = {
      group,
      body,
      bodyBaseY: body ? body.position.y : 0,
      material,
      baseEmissive: material.emissive.clone(),
      fill,
      bar,
      statusDots,
      baseY,
      target: new THREE.Vector3(point.x, 0, point.z),
      flashUntil: 0,
      flashColor: new THREE.Color(0xffffff),
      deathAt: 0,
    };
    this.unitVisuals.set(unit.id, visual);
    return visual;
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
      return;
    }
    if (event.type === 'burst') {
      this.spawnBurst(event.hex, event.radius ?? 1);
      return;
    }
    const colorByType = {
      attack: 0xffd27f,
      retaliate: 0xff9a6b,
      damage: 0xff4d5e,
      heal: 0x7cf0a8,
      death: 0xffffff,
      card: 0xa98bff,
      status: 0x7fd7ff,
    };
    const color = colorByType[event.type];
    if (!color) return;
    const id = event.unit ?? event.target ?? event.attacker;
    const visual = this.unitVisuals.get(id);
    if (!visual) return;
    visual.flashColor.setHex(color);
    visual.flashUntil = this.time + 0.28;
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
      const point = hex.center(unit.hex);
      visual.target.set(point.x, 0, point.z);
      const factor = Math.min(1, dt * 14);
      visual.group.position.x += (visual.target.x - visual.group.position.x) * factor;
      visual.group.position.z += (visual.target.z - visual.group.position.z) * factor;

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
          visual.body.position.y =
            visual.bodyBaseY + Math.sin(this.time * 2.2 + unit.id) * 0.02;
        }
      }

      const ratio = Math.max(0, unit.health / unit.maxHealth);
      visual.fill.scale.x = Math.max(0.001, ratio);
      visual.fill.position.x = -0.41 * (1 - ratio);
      visual.bar.quaternion.copy(this.camera.quaternion);

      for (const { status, dot } of visual.statusDots) {
        if (status === 'ward') dot.visible = unit.wardRounds > 0;
        else if (status === 'poison') dot.visible = unit.poisonRounds > 0;
        else if (status === 'marked') dot.visible = unit.markedRounds > 0;
        else if (status === 'rooted') dot.visible = unit.rooted > 0;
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
        effect.mesh.geometry.dispose();
        effect.material.dispose();
        this.effects.splice(index, 1);
        continue;
      }
      const progress = 1 - effect.life / effect.maxLife;
      effect.material.opacity = 0.9 * (1 - progress);
      if (effect.grow) effect.mesh.scale.setScalar(1 + progress * effect.grow);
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
    this.renderer.render(this.scene, this.camera);
  }
}

export function createView(canvas) {
  return new BattleView(canvas);
}
