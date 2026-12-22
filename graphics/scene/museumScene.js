import * as THREE from 'three';
import { CameraController } from '../controls/cameraController.js';
import {
  buildOfficialLogoObject,
  createCodeCardTexture,
  createFloorTexture,
  createPlaqueTexture,
  createRoomSignTexture,
} from '../loaders/assetLoader.js';
import { computeRoomLayout, ROOM_METADATA } from './rooms.js';

const QUALITY_PRESETS = {
  low: { maxDpr: 1.0, shadows: false, antialias: false, spotlightLimit: 2 },
  medium: { maxDpr: 1.5, shadows: true, antialias: true, spotlightLimit: 4 },
  high: { maxDpr: 2.0, shadows: true, antialias: true, spotlightLimit: 6 },
};

const PEDESTAL_STYLES = {
  obsidian: { color: 0x181b22, metalness: 0.45, roughness: 0.28, trim: 0xc9a86a, vitrine: false },
  marble: { color: 0xd9d3c7, metalness: 0.08, roughness: 0.35, trim: 0xc9a86a, vitrine: false },
  'brushed-bronze': { color: 0x3b3124, metalness: 0.78, roughness: 0.32, trim: 0xe3c283, vitrine: false },
  'glass-vitrine': { color: 0x1b1e27, metalness: 0.4, roughness: 0.25, trim: 0x568bff, vitrine: true },
};

export class MuseumScene {
  constructor(container, options = {}) {
    this.container = container;
    this.onSelectExhibit = options.onSelectExhibit || (() => {});
    this.onHoverExhibit = options.onHoverExhibit || (() => {});
    this.quality = QUALITY_PRESETS[options.quality] ? options.quality : 'medium';
    this.reducedMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches || false;
    this.accentHex = options.accentColor || '#C9A86A';

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x101114);
    this.scene.fog = new THREE.FogExp2(0x101114, 0.022);

    const width = Math.max(container.clientWidth || 800, 320);
    const height = Math.max(container.clientHeight || 520, 280);

    this.camera = new THREE.PerspectiveCamera(44, width / height, 0.1, 90);
    this.camera.position.set(0, 6.2, 12.6);

    const preset = QUALITY_PRESETS[this.quality];
    this.renderer = new THREE.WebGLRenderer({
      antialias: preset.antialias,
      powerPreference: 'high-performance',
    });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, preset.maxDpr));
    this.renderer.setSize(width, height);
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.08;
    this.renderer.shadowMap.enabled = preset.shadows;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;

    this.container.innerHTML = '';
    this.container.appendChild(this.renderer.domElement);
    this.renderer.domElement.style.display = 'block';
    this.renderer.domElement.style.width = '100%';
    this.renderer.domElement.style.height = '100%';

    this.controls = new CameraController(this.camera, this.renderer.domElement, this.reducedMotion);

    // Shared reusable architectural materials (avoid per-object allocations)
    this.sharedMaterials = this._createSharedMaterials();

    this.roomGroup = new THREE.Group();
    this.scene.add(this.roomGroup);

    this.exhibitsGroup = new THREE.Group();
    this.scene.add(this.exhibitsGroup);

    this.exhibitEntries = new Map(); // exhibitId -> { group, logoAnchor, hitMesh, ringMat, spotLight, position }
    this.interactiveMeshes = [];
    this.hoveredId = null;
    this.selectedId = null;
    this.currentRoom = 'main-hall';
    this.currentExhibits = [];
    this.renderGeneration = 0;

    this.raycaster = new THREE.Raycaster();
    this.pointer = new THREE.Vector2();
    this.pointerDownPos = { x: 0, y: 0 };

    this.clock = new THREE.Clock();
    this.rafId = null;
    this.isVisible = true;
    this.isDisposed = false;

    this._setupBaseLighting();
    this._bindEvents();
    this._startLoop();
  }

  _createSharedMaterials() {
    const floorTex = createFloorTexture();
    return {
      floor: new THREE.MeshStandardMaterial({
        map: floorTex,
        color: 0xffffff,
        roughness: 0.24,
        metalness: 0.28,
      }),
      ceiling: new THREE.MeshStandardMaterial({
        color: 0x111319,
        roughness: 0.9,
        metalness: 0.1,
      }),
      skylight: new THREE.MeshBasicMaterial({
        color: 0xffe9c7,
        transparent: true,
        opacity: 0.18,
      }),
      lightBeam: new THREE.MeshBasicMaterial({
        color: 0xfff0d4,
        transparent: true,
        opacity: 0.045,
        side: THREE.DoubleSide,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
      }),
      wall: new THREE.MeshStandardMaterial({
        color: 0x181a21,
        roughness: 0.78,
        metalness: 0.1,
      }),
      column: new THREE.MeshStandardMaterial({
        color: 0x222630,
        roughness: 0.52,
        metalness: 0.18,
      }),
      gold: new THREE.MeshStandardMaterial({
        color: new THREE.Color(this.accentHex),
        metalness: 0.78,
        roughness: 0.24,
      }),
      darkMetal: new THREE.MeshStandardMaterial({
        color: 0x252831,
        metalness: 0.68,
        roughness: 0.35,
      }),
      benchWood: new THREE.MeshStandardMaterial({
        color: 0x2c2621,
        roughness: 0.62,
        metalness: 0.08,
      }),
      foliage: new THREE.MeshStandardMaterial({
        color: 0x3b6c55,
        roughness: 0.68,
        metalness: 0.05,
      }),
      glass: new THREE.MeshPhysicalMaterial({
        color: 0xdce8ff,
        transparent: true,
        opacity: 0.18,
        roughness: 0.08,
        metalness: 0.05,
        transmission: 0.35,
        depthWrite: false,
      }),
    };
  }

  _setupBaseLighting() {
    const hemi = new THREE.HemisphereLight(0xeef2ff, 0x14161c, 0.75);
    this.scene.add(hemi);

    const key = new THREE.DirectionalLight(0xfff4e2, 0.9);
    key.position.set(6, 12, 8);
    key.castShadow = QUALITY_PRESETS[this.quality].shadows;
    key.shadow.mapSize.set(1024, 1024);
    key.shadow.camera.near = 1;
    key.shadow.camera.far = 36;
    key.shadow.camera.left = -14;
    key.shadow.camera.right = 14;
    key.shadow.camera.top = 14;
    key.shadow.camera.bottom = -14;
    key.shadow.bias = -0.0005;
    this.scene.add(key);
    this.keyLight = key;

    const rim = new THREE.DirectionalLight(0x568bff, 0.32);
    rim.position.set(-9, 7, -8);
    this.scene.add(rim);
  }

  async setRoomData(roomId, exhibits, accentColor) {
    if (this.isDisposed) return;
    const gen = ++this.renderGeneration;
    if (accentColor && accentColor !== this.accentHex) {
      this.accentHex = accentColor;
      this.sharedMaterials.gold.color.set(accentColor);
    }

    this.currentRoom = roomId || 'main-hall';
    this.currentExhibits = Array.isArray(exhibits) ? exhibits : [];
    this.selectedId = null;
    this.hoveredId = null;

    this._clearGroup(this.roomGroup);
    this._clearGroup(this.exhibitsGroup);
    this.exhibitEntries.clear();
    this.interactiveMeshes = [];

    const layout = computeRoomLayout(this.currentRoom, this.currentExhibits);
    this._buildArchitecture(this.currentRoom, layout.bounds);

    const meta = ROOM_METADATA[this.currentRoom] || ROOM_METADATA['main-hall'];
    this.controls.setRoomDefaults(meta.overviewPos, meta.overviewTarget, layout.bounds);

    await this._populateExhibits(layout.placements, gen);
  }

  _buildArchitecture(roomId, bounds) {
    const { width, depth } = bounds;
    const wallHeight = 7.4;

    // Polished architectural stone floor
    const floorGeo = new THREE.PlaneGeometry(width, depth);
    const floor = new THREE.Mesh(floorGeo, this.sharedMaterials.floor);
    floor.rotation.x = -Math.PI / 2;
    floor.receiveShadow = true;
    this.roomGroup.add(floor);

    // Architectural ceiling with recessed skylight atrium
    const ceiling = new THREE.Mesh(
      new THREE.PlaneGeometry(width, depth),
      this.sharedMaterials.ceiling
    );
    ceiling.rotation.x = Math.PI / 2;
    ceiling.position.y = wallHeight;
    this.roomGroup.add(ceiling);

    const skylight = new THREE.Mesh(
      new THREE.PlaneGeometry(width * 0.42, depth * 0.38),
      this.sharedMaterials.skylight
    );
    skylight.rotation.x = Math.PI / 2;
    skylight.position.set(0, wallHeight - 0.03, -1.0);
    this.roomGroup.add(skylight);

    // Subtle rotunda brass floor rings guiding the eye to the centerpiece
    const rotundaRingOuter = new THREE.Mesh(
      new THREE.RingGeometry(2.65, 2.74, 48),
      this.sharedMaterials.gold
    );
    rotundaRingOuter.rotation.x = -Math.PI / 2;
    rotundaRingOuter.position.set(0, 0.012, -1.2);
    const rotundaRingInner = new THREE.Mesh(
      new THREE.RingGeometry(1.72, 1.77, 48),
      this.sharedMaterials.gold
    );
    rotundaRingInner.rotation.x = -Math.PI / 2;
    rotundaRingInner.position.set(0, 0.012, -1.2);
    this.roomGroup.add(rotundaRingOuter, rotundaRingInner);

    // Subtle atmospheric dust motes drifting through the skylight (disabled for reduced motion)
    if (!this.reducedMotion && this.quality !== 'low') {
      const moteCount = this.quality === 'high' ? 90 : 48;
      const positions = new Float32Array(moteCount * 3);
      for (let i = 0; i < moteCount; i++) {
        positions[i * 3] = (Math.random() - 0.5) * (width * 0.72);
        positions[i * 3 + 1] = 0.8 + Math.random() * (wallHeight - 1.4);
        positions[i * 3 + 2] = (Math.random() - 0.5) * (depth * 0.72);
      }
      const moteGeo = new THREE.BufferGeometry();
      moteGeo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
      const moteMat = new THREE.PointsMaterial({
        color: 0xe6cfa0,
        size: 0.06,
        transparent: true,
        opacity: 0.35,
        depthWrite: false,
      });
      this.dustMotes = new THREE.Points(moteGeo, moteMat);
      this.roomGroup.add(this.dustMotes);
    } else {
      this.dustMotes = null;
    }

    // Back wall, left wall, right wall
    const backWall = new THREE.Mesh(
      new THREE.BoxGeometry(width, wallHeight, 0.35),
      this.sharedMaterials.wall
    );
    backWall.position.set(0, wallHeight / 2, -depth / 2);
    backWall.receiveShadow = true;
    this.roomGroup.add(backWall);

    const leftWall = new THREE.Mesh(
      new THREE.BoxGeometry(0.35, wallHeight, depth),
      this.sharedMaterials.wall
    );
    leftWall.position.set(-width / 2, wallHeight / 2, 0);
    leftWall.receiveShadow = true;
    this.roomGroup.add(leftWall);

    const rightWall = new THREE.Mesh(
      new THREE.BoxGeometry(0.35, wallHeight, depth),
      this.sharedMaterials.wall
    );
    rightWall.position.set(width / 2, wallHeight / 2, 0);
    rightWall.receiveShadow = true;
    this.roomGroup.add(rightWall);

    // Architectural brass dado rail along back wall
    const rail = new THREE.Mesh(
      new THREE.BoxGeometry(width - 0.8, 0.07, 0.08),
      this.sharedMaterials.gold
    );
    rail.position.set(0, 0.9, -depth / 2 + 0.2);
    this.roomGroup.add(rail);

    // Modern gallery archway framing the back centerpiece
    const archWidth = 7.2;
    const archHeight = 5.4;
    const pillarGeo = new THREE.BoxGeometry(0.32, archHeight, 0.42);
    const leftPillar = new THREE.Mesh(pillarGeo, this.sharedMaterials.gold);
    leftPillar.position.set(-archWidth / 2, archHeight / 2, -depth / 2 + 0.35);
    const rightPillar = new THREE.Mesh(pillarGeo, this.sharedMaterials.gold);
    rightPillar.position.set(archWidth / 2, archHeight / 2, -depth / 2 + 0.35);
    const lintel = new THREE.Mesh(
      new THREE.BoxGeometry(archWidth + 0.32, 0.28, 0.42),
      this.sharedMaterials.gold
    );
    lintel.position.set(0, archHeight, -depth / 2 + 0.35);
    this.roomGroup.add(leftPillar, rightPillar, lintel);

    // Room Signage plaque mounted inside the architectural arch
    const meta = ROOM_METADATA[roomId] || ROOM_METADATA['main-hall'];
    const signTex = createRoomSignTexture(meta.title, meta.subtitle);
    const signMat = new THREE.MeshStandardMaterial({
      map: signTex,
      roughness: 0.32,
      metalness: 0.15,
    });
    const signMesh = new THREE.Mesh(new THREE.PlaneGeometry(5.6, 1.2), signMat);
    signMesh.position.set(0, 4.35, -depth / 2 + 0.24);
    this.roomGroup.add(signMesh);

    // Instanced fluted columns along left and right walls
    const colPositions = [];
    for (let z = -depth / 2 + 3; z <= depth / 2 - 3; z += 5.2) {
      colPositions.push([-width / 2 + 0.8, z]);
      colPositions.push([width / 2 - 0.8, z]);
    }
    const columnGeo = new THREE.CylinderGeometry(0.32, 0.36, wallHeight, 12);
    const columnsInstanced = new THREE.InstancedMesh(
      columnGeo,
      this.sharedMaterials.column,
      colPositions.length
    );
    const dummy = new THREE.Object3D();
    colPositions.forEach(([x, z], idx) => {
      dummy.position.set(x, wallHeight / 2, z);
      dummy.updateMatrix();
      columnsInstanced.setMatrixAt(idx, dummy.matrix);
    });
    columnsInstanced.receiveShadow = true;
    this.roomGroup.add(columnsInstanced);

    // Instanced ceiling track light fixtures
    const lightFixtureGeo = new THREE.CylinderGeometry(0.11, 0.14, 0.34, 8);
    const lightPositions = [];
    for (let x = -width / 3; x <= width / 3; x += 4.5) {
      lightPositions.push([x, -depth / 4]);
      lightPositions.push([x, depth / 6]);
    }
    const fixturesInstanced = new THREE.InstancedMesh(
      lightFixtureGeo,
      this.sharedMaterials.darkMetal,
      lightPositions.length
    );
    lightPositions.forEach(([x, z], idx) => {
      dummy.position.set(x, wallHeight - 0.3, z);
      dummy.updateMatrix();
      fixturesInstanced.setMatrixAt(idx, dummy.matrix);
    });
    this.roomGroup.add(fixturesInstanced);

    // Museum benches along the foreground aisle
    this._addMuseumBench(-4.8, depth / 2 - 4.0);
    this._addMuseumBench(4.8, depth / 2 - 4.0);

    // Discreet geometric planters in the back corners
    this._addGeometricPlanter(-width / 2 + 1.8, -depth / 2 + 1.8);
    this._addGeometricPlanter(width / 2 - 1.8, -depth / 2 + 1.8);

    // Connected wing portals on side walls
    this._addPortalFrame(-width / 2 + 0.25, 0, Math.PI / 2);
    this._addPortalFrame(width / 2 - 0.25, 0, -Math.PI / 2);
  }

  _addMuseumBench(x, z) {
    const bench = new THREE.Group();
    const seat = new THREE.Mesh(
      new THREE.BoxGeometry(2.6, 0.14, 0.72),
      this.sharedMaterials.benchWood
    );
    seat.position.y = 0.48;
    seat.castShadow = true;
    seat.receiveShadow = true;

    const legGeo = new THREE.BoxGeometry(0.12, 0.44, 0.56);
    const legL = new THREE.Mesh(legGeo, this.sharedMaterials.darkMetal);
    legL.position.set(-1.05, 0.22, 0);
    const legR = new THREE.Mesh(legGeo, this.sharedMaterials.darkMetal);
    legR.position.set(1.05, 0.22, 0);

    bench.add(seat, legL, legR);
    bench.position.set(x, 0, z);
    this.roomGroup.add(bench);
  }

  _addGeometricPlanter(x, z) {
    const group = new THREE.Group();
    const pot = new THREE.Mesh(
      new THREE.CylinderGeometry(0.45, 0.36, 0.72, 8),
      this.sharedMaterials.column
    );
    pot.position.y = 0.36;
    const rim = new THREE.Mesh(
      new THREE.TorusGeometry(0.44, 0.025, 6, 8),
      this.sharedMaterials.gold
    );
    rim.rotation.x = Math.PI / 2;
    rim.position.y = 0.72;

    const foliage1 = new THREE.Mesh(
      new THREE.DodecahedronGeometry(0.42, 0),
      this.sharedMaterials.foliage
    );
    foliage1.position.set(0, 1.12, 0);
    const foliage2 = new THREE.Mesh(
      new THREE.IcosahedronGeometry(0.28, 0),
      this.sharedMaterials.foliage
    );
    foliage2.position.set(0.22, 1.44, 0.08);

    group.add(pot, rim, foliage1, foliage2);
    group.position.set(x, 0, z);
    this.roomGroup.add(group);
  }

  _addPortalFrame(x, z, rotY) {
    const portal = new THREE.Group();
    const frameMat = this.sharedMaterials.darkMetal;
    const sideGeo = new THREE.BoxGeometry(0.18, 3.6, 0.24);
    const left = new THREE.Mesh(sideGeo, frameMat);
    left.position.set(-1.15, 1.8, 0);
    const right = new THREE.Mesh(sideGeo, frameMat);
    right.position.set(1.15, 1.8, 0);
    const top = new THREE.Mesh(new THREE.BoxGeometry(2.48, 0.2, 0.24), this.sharedMaterials.gold);
    top.position.set(0, 3.65, 0);
    const recess = new THREE.Mesh(
      new THREE.PlaneGeometry(2.12, 3.55),
      new THREE.MeshBasicMaterial({ color: 0x0b0c10 })
    );
    recess.position.set(0, 1.78, -0.02);
    portal.add(left, right, top, recess);
    portal.position.set(x, 0, z);
    portal.rotation.y = rotY;
    this.roomGroup.add(portal);
  }

  async _populateExhibits(placements, gen) {
    const spotlightLimit = QUALITY_PRESETS[this.quality].spotlightLimit;

    for (let i = 0; i < placements.length; i++) {
      if (this.isDisposed || gen !== this.renderGeneration) return;
      const item = placements[i];
      const exhibit = item.exhibit;
      const project = exhibit.project;
      const techs = project.technologies || [];
      const primaryLang = (project.primary_language || '').toLowerCase();
      const primaryTech =
        (this.currentRoom === 'framework-hall'
          ? techs.find((t) => t.category === 'framework')
          : null) ||
        techs.find((t) => t.name.toLowerCase() === primaryLang || t.slug === primaryLang) ||
        techs[0];
      const logoPath = primaryTech?.logo_path || '/assets/logos/rust.svg';
      const accentHex = primaryTech?.accent_hex || this.accentHex;
      const pedStyle = PEDESTAL_STYLES[exhibit.pedestal_type] || PEDESTAL_STYLES.obsidian;

      const group = new THREE.Group();
      group.position.set(item.x, 0, item.z);
      group.rotation.y = item.rotationY;

      const baseScale = item.isCenterpiece ? 1.18 : 1.0;

      // Pedestal plinth
      const plinthMat = new THREE.MeshStandardMaterial({
        color: pedStyle.color,
        metalness: pedStyle.metalness,
        roughness: pedStyle.roughness,
      });

      const lowerBase = new THREE.Mesh(
        new THREE.BoxGeometry(1.56 * baseScale, 0.16, 1.56 * baseScale),
        this.sharedMaterials.darkMetal
      );
      lowerBase.position.y = 0.08;
      lowerBase.receiveShadow = true;

      const column = new THREE.Mesh(
        new THREE.BoxGeometry(1.28 * baseScale, 1.18, 1.28 * baseScale),
        plinthMat
      );
      column.position.y = 0.75;
      column.castShadow = QUALITY_PRESETS[this.quality].shadows;
      column.receiveShadow = true;

      const cap = new THREE.Mesh(
        new THREE.BoxGeometry(1.38 * baseScale, 0.08, 1.38 * baseScale),
        this.sharedMaterials.darkMetal
      );
      cap.position.y = 1.38;

      // Illuminated highlight ring around pedestal top
      const ringMat = new THREE.MeshStandardMaterial({
        color: new THREE.Color(pedStyle.trim),
        emissive: new THREE.Color(pedStyle.trim),
        emissiveIntensity: exhibit.featured ? 0.55 : 0.2,
        metalness: 0.7,
        roughness: 0.25,
      });
      const ring = new THREE.Mesh(
        new THREE.BoxGeometry(1.4 * baseScale, 0.035, 1.4 * baseScale),
        ringMat
      );
      ring.position.y = 1.43;

      group.add(lowerBase, column, cap, ring);

      // Glass vitrine enclosure for glass-vitrine pedestals
      if (pedStyle.vitrine) {
        const vitrine = new THREE.Mesh(
          new THREE.BoxGeometry(1.26 * baseScale, 1.46, 1.26 * baseScale),
          this.sharedMaterials.glass
        );
        vitrine.position.y = 2.18;
        group.add(vitrine);
      }

      // Museum nameplate plaque mounted on the front face of the pedestal
      const plaqueTex = createPlaqueTexture(
        project.name,
        project.owner,
        project.primary_language,
        project.stars,
        project.is_demo
      );
      const plaqueMesh = new THREE.Mesh(
        new THREE.PlaneGeometry(1.06 * baseScale, 0.4 * baseScale),
        new THREE.MeshStandardMaterial({ map: plaqueTex, roughness: 0.35, metalness: 0.2 })
      );
      plaqueMesh.position.set(0, 0.96, 0.65 * baseScale + 0.01);
      group.add(plaqueMesh);

      // Subtle floating geometric code cube accent on centerpiece exhibits
      if (item.isCenterpiece) {
        const wireCube = new THREE.Mesh(
          new THREE.BoxGeometry(1.52, 1.52, 1.52),
          new THREE.MeshBasicMaterial({
            color: new THREE.Color(this.accentHex),
            wireframe: true,
            transparent: true,
            opacity: 0.14,
          })
        );
        wireCube.position.y = 2.25;
        group.add(wireCube);
      }

      // Floating holographic repository code card behind the pedestal
      const codeTex = createCodeCardTexture(project, accentHex);
      const codeCard = new THREE.Mesh(
        new THREE.PlaneGeometry(1.52 * baseScale, 0.95 * baseScale),
        new THREE.MeshBasicMaterial({
          map: codeTex,
          transparent: true,
          opacity: 0.88,
          side: THREE.DoubleSide,
        })
      );
      codeCard.position.set(0, 2.38, -0.82 * baseScale);
      group.add(codeCard);

      // Volumetric gallery light cone descending onto the pedestal
      if (this.quality !== 'low') {
        const coneGeo = new THREE.ConeGeometry(1.38 * baseScale, 5.2, 20, 1, true);
        const cone = new THREE.Mesh(coneGeo, this.sharedMaterials.lightBeam);
        cone.position.set(0, 4.1, 0);
        group.add(cone);
      }

      // Official 3D logo anchor above the pedestal
      const logoAnchor = new THREE.Group();
      logoAnchor.position.set(0, 2.22, 0.08);
      group.add(logoAnchor);

      const logoObj = await buildOfficialLogoObject(logoPath, accentHex, this.quality);
      if (this.isDisposed || gen !== this.renderGeneration) return;
      if (item.isCenterpiece) {
        logoObj.scale.multiplyScalar(1.18);
      }
      logoAnchor.add(logoObj);

      // Dedicated exhibition spotlight (capped per quality tier)
      let spotLight = null;
      if (i < spotlightLimit) {
        spotLight = new THREE.SpotLight(0xfff1d6, item.isCenterpiece ? 18 : 12, 11, Math.PI * 0.24, 0.65, 1.6);
        spotLight.position.set(0, 5.8, 1.4);
        spotLight.target = logoAnchor;
        group.add(spotLight);
      }

      // Invisible generous raycast hit box covering pedestal + sculpture
      const hitMesh = new THREE.Mesh(
        new THREE.BoxGeometry(1.65 * baseScale, 3.0, 1.65 * baseScale),
        new THREE.MeshBasicMaterial({ visible: false })
      );
      hitMesh.position.y = 1.5;
      hitMesh.userData.exhibitId = exhibit.id;
      group.add(hitMesh);

      this.interactiveMeshes.push(hitMesh);
      this.exhibitsGroup.add(group);

      this.exhibitEntries.set(exhibit.id, {
        exhibit,
        group,
        logoAnchor,
        hitMesh,
        ringMat,
        spotLight,
        baseEmissive: exhibit.featured ? 0.55 : 0.2,
        worldPos: new THREE.Vector3(item.x, 0, item.z),
      });
    }
  }

  selectExhibit(exhibitId, notify = false) {
    if (this.selectedId && this.exhibitEntries.has(this.selectedId)) {
      const prev = this.exhibitEntries.get(this.selectedId);
      prev.ringMat.emissiveIntensity = prev.baseEmissive;
    }

    this.selectedId = exhibitId;
    if (!exhibitId || !this.exhibitEntries.has(exhibitId)) {
      return;
    }

    const entry = this.exhibitEntries.get(exhibitId);
    entry.ringMat.emissiveIntensity = 1.4;
    this.controls.focusExhibit(entry.worldPos);

    if (notify) {
      this.onSelectExhibit(exhibitId);
    }
  }

  resetCamera() {
    this.selectedId = null;
    for (const entry of this.exhibitEntries.values()) {
      entry.ringMat.emissiveIntensity = entry.baseEmissive;
    }
    this.controls.reset();
  }

  setViewMode(mode) {
    const selected = this.selectedId ? this.exhibitEntries.get(this.selectedId) : null;
    this.controls.setViewMode(mode, selected?.worldPos || null);
  }

  toggleFirstPerson(enabled) {
    this.controls.setFirstPerson(enabled);
  }

  setQuality(level) {
    if (!QUALITY_PRESETS[level] || level === this.quality) return;
    this.quality = level;
    const preset = QUALITY_PRESETS[level];
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, preset.maxDpr));
    this.renderer.shadowMap.enabled = preset.shadows;
    if (this.keyLight) {
      this.keyLight.castShadow = preset.shadows;
    }
    this.setRoomData(this.currentRoom, this.currentExhibits, this.accentHex);
  }

  _bindEvents() {
    const el = this.renderer.domElement;

    this._onPointerDown = (e) => {
      this.pointerDownPos = { x: e.clientX, y: e.clientY };
    };

    this._onPointerMove = (e) => {
      const rect = el.getBoundingClientRect();
      this.pointer.x = ((e.clientX - rect.left) / rect.width) * 2 - 1;
      this.pointer.y = -((e.clientY - rect.top) / rect.height) * 2 + 1;

      this.raycaster.setFromCamera(this.pointer, this.camera);
      const hits = this.raycaster.intersectObjects(this.interactiveMeshes, false);
      const hitId = hits.length > 0 ? hits[0].object.userData.exhibitId : null;

      if (hitId !== this.hoveredId) {
        if (this.hoveredId && this.hoveredId !== this.selectedId) {
          const prev = this.exhibitEntries.get(this.hoveredId);
          if (prev) prev.ringMat.emissiveIntensity = prev.baseEmissive;
        }
        this.hoveredId = hitId;
        if (hitId && hitId !== this.selectedId) {
          const curr = this.exhibitEntries.get(hitId);
          if (curr) curr.ringMat.emissiveIntensity = 0.95;
        }
        el.style.cursor = hitId ? 'pointer' : 'grab';
        this.onHoverExhibit(hitId);
      }
    };

    this._onPointerUp = (e) => {
      const dist = Math.hypot(
        e.clientX - this.pointerDownPos.x,
        e.clientY - this.pointerDownPos.y
      );
      if (dist > 6) return; // Ignore orbit drags

      const rect = el.getBoundingClientRect();
      this.pointer.x = ((e.clientX - rect.left) / rect.width) * 2 - 1;
      this.pointer.y = -((e.clientY - rect.top) / rect.height) * 2 + 1;
      this.raycaster.setFromCamera(this.pointer, this.camera);
      const hits = this.raycaster.intersectObjects(this.interactiveMeshes, false);
      if (hits.length > 0) {
        const exhibitId = hits[0].object.userData.exhibitId;
        this.selectExhibit(exhibitId, true);
      }
    };

    this._onResize = () => {
      if (this.isDisposed) return;
      const w = Math.max(this.container.clientWidth || 800, 320);
      const h = Math.max(this.container.clientHeight || 520, 280);
      this.camera.aspect = w / h;
      this.camera.updateProjectionMatrix();
      this.renderer.setSize(w, h);
    };

    this._onVisibility = () => {
      this.isVisible = !document.hidden;
      if (this.isVisible) {
        this.clock.getDelta();
      }
    };

    el.addEventListener('pointerdown', this._onPointerDown);
    el.addEventListener('pointermove', this._onPointerMove);
    el.addEventListener('pointerup', this._onPointerUp);
    document.addEventListener('visibilitychange', this._onVisibility);

    this.resizeObserver = new ResizeObserver(this._onResize);
    this.resizeObserver.observe(this.container);

    if (typeof IntersectionObserver !== 'undefined') {
      this.intersectionObserver = new IntersectionObserver((entries) => {
        const entry = entries[0];
        this.isVisible = Boolean(entry?.isIntersecting) && !document.hidden;
      });
      this.intersectionObserver.observe(this.container);
    }
  }

  _startLoop() {
    const tick = () => {
      if (this.isDisposed) return;
      this.rafId = requestAnimationFrame(tick);
      if (!this.isVisible) return;

      const dt = Math.min(this.clock.getDelta(), 0.05);
      this.controls.update(dt);

      // Gentle ambient motion: subtle dust drift + float/rotate on active sculpture
      if (!this.reducedMotion) {
        if (this.dustMotes) {
          this.dustMotes.rotation.y += dt * 0.015;
        }
        const t = this.clock.elapsedTime;
        for (const [id, entry] of this.exhibitEntries.entries()) {
          const isActive = id === this.selectedId || id === this.hoveredId;
          const targetY = isActive ? 2.34 : 2.22 + Math.sin(t * 1.4 + entry.worldPos.x) * 0.03;
          entry.logoAnchor.position.y += (targetY - entry.logoAnchor.position.y) * Math.min(1, dt * 6);
          if (isActive) {
            entry.logoAnchor.rotation.y += dt * 0.55;
          }
        }
      }

      this.renderer.render(this.scene, this.camera);
    };
    tick();
  }

  _clearGroup(group) {
    while (group.children.length > 0) {
      const child = group.children[0];
      group.remove(child);
      child.traverse((node) => {
        if (node.geometry) node.geometry.dispose();
        if (node.material) {
          const mats = Array.isArray(node.material) ? node.material : [node.material];
          for (const mat of mats) {
            if (!Object.values(this.sharedMaterials).includes(mat)) {
              if (mat.map && !mat.map.userData?.cached) mat.map.dispose();
              mat.dispose();
            }
          }
        }
      });
    }
  }

  dispose() {
    this.isDisposed = true;
    if (this.rafId) cancelAnimationFrame(this.rafId);

    const el = this.renderer.domElement;
    el.removeEventListener('pointerdown', this._onPointerDown);
    el.removeEventListener('pointermove', this._onPointerMove);
    el.removeEventListener('pointerup', this._onPointerUp);
    document.removeEventListener('visibilitychange', this._onVisibility);

    this.resizeObserver?.disconnect();
    this.intersectionObserver?.disconnect();
    this.controls.dispose();
    this._clearGroup(this.roomGroup);
    this._clearGroup(this.exhibitsGroup);

    for (const mat of Object.values(this.sharedMaterials)) {
      mat.dispose();
    }
    this.renderer.dispose();
  }
}
