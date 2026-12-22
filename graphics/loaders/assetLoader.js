import * as THREE from 'three';
import { SVGLoader } from 'three/examples/jsm/loaders/SVGLoader.js';

const svgLoader = new SVGLoader();
const svgCache = new Map();
const textureCache = new Map();

/**
 * Loads an official technology SVG and builds either an extruded 3D emblem
 * (when paths are geometrically clean) or a crisp high-resolution textured
 * museum glass medallion so brand proportions and colors remain faithful.
 */
export async function buildOfficialLogoObject(logoPath, accentHex = '#C9A86A', quality = 'medium') {
  const group = new THREE.Group();
  group.name = 'official-logo-piece';

  const safePath = typeof logoPath === 'string' && logoPath.startsWith('/assets/logos/')
    ? logoPath
    : '/assets/logos/rust.svg';

  const svgText = await fetchSvgText(safePath);
  if (!svgText) {
    return buildFallbackMonolith(accentHex);
  }

  // Prefer crisp textured glass medallion for complex gradient/filter SVGs,
  // and true 3D extrusion for clean single-layer vector marks (like Rust, Leptos, Go, etc.).
  const hasComplexFeatures = /<linearGradient|<radialGradient|<clipPath|<filter|<mask|<image/i.test(svgText);

  if (!hasComplexFeatures) {
    try {
      const extruded = buildExtrudedSvg(svgText, accentHex, quality);
      if (extruded) {
        group.add(extruded);
        return group;
      }
    } catch {
      // Fall back cleanly to crisp SVG texture plane
    }
  }

  const plaque = await buildTexturedSvgMedallion(safePath, svgText, accentHex);
  group.add(plaque);
  return group;
}

async function fetchSvgText(path) {
  if (svgCache.has(path)) {
    return svgCache.get(path);
  }
  try {
    const res = await fetch(path, { credentials: 'same-origin' });
    if (!res.ok) return null;
    const text = await res.text();
    if (!text.includes('<svg')) return null;
    svgCache.set(path, text);
    return text;
  } catch {
    return null;
  }
}

function buildExtrudedSvg(svgText, accentHex, quality) {
  const parsed = svgLoader.parse(svgText);
  if (!parsed.paths || parsed.paths.length === 0 || parsed.paths.length > 48) {
    return null;
  }

  const root = new THREE.Group();
  const curveSegments = quality === 'high' ? 12 : quality === 'low' ? 4 : 8;
  const depth = 6;
  let meshCount = 0;

  for (let i = 0; i < parsed.paths.length; i++) {
    const path = parsed.paths[i];
    const fill = path.userData?.style?.fill;
    if (fill === 'none') continue;

    let color = new THREE.Color(path.color || accentHex);
    // Elevate pure-black monochrome official icons (e.g., Rust gear, GitHub, Next.js)
    // into brushed metallic bronze/ivory so they read clearly under gallery lighting.
    const luminance = color.r * 0.299 + color.g * 0.587 + color.b * 0.114;
    const isNearBlack = luminance < 0.12;
    if (isNearBlack) {
      color = new THREE.Color(accentHex || '#E5C687');
    }

    const shapes = SVGLoader.createShapes(path);
    if (!shapes.length) continue;

    const material = new THREE.MeshStandardMaterial({
      color,
      metalness: isNearBlack ? 0.62 : 0.28,
      roughness: isNearBlack ? 0.28 : 0.36,
      emissive: color.clone().multiplyScalar(0.08),
    });

    for (const shape of shapes) {
      if (meshCount > 64) return null;
      const geometry = new THREE.ExtrudeGeometry(shape, {
        depth,
        bevelEnabled: quality !== 'low',
        bevelThickness: 0.9,
        bevelSize: 0.6,
        bevelSegments: 2,
        curveSegments,
      });
      const mesh = new THREE.Mesh(geometry, material);
      mesh.castShadow = quality !== 'low';
      mesh.receiveShadow = true;
      mesh.position.z = i * 0.15;
      root.add(mesh);
      meshCount++;
    }
  }

  if (meshCount === 0) return null;

  // Flip Y (SVG coordinates are top-down) and normalize to ~0.95m museum sculpture scale
  root.scale.y = -1;
  const box = new THREE.Box3().setFromObject(root);
  const size = new THREE.Vector3();
  const center = new THREE.Vector3();
  box.getSize(size);
  box.getCenter(center);

  const maxDim = Math.max(size.x, size.y, 0.001);
  const targetSize = 0.92;
  const scaleFactor = targetSize / maxDim;

  const wrapper = new THREE.Group();
  root.position.set(-center.x, -center.y, -center.z);
  wrapper.add(root);
  wrapper.scale.setScalar(scaleFactor);

  return wrapper;
}

async function buildTexturedSvgMedallion(path, svgText, accentHex) {
  let texture = textureCache.get(path);
  if (!texture) {
    texture = await rasterizeSvgToTexture(svgText, accentHex);
    if (texture) {
      textureCache.set(path, texture);
    }
  }

  const group = new THREE.Group();

  // Sleek dark obsidian & brass museum mounting slab
  const slabGeo = new THREE.BoxGeometry(1.06, 1.06, 0.09);
  const slabMat = new THREE.MeshStandardMaterial({
    color: 0x181b22,
    metalness: 0.55,
    roughness: 0.25,
  });
  const slab = new THREE.Mesh(slabGeo, slabMat);
  slab.castShadow = true;
  slab.receiveShadow = true;
  group.add(slab);

  // Subtle gold trim frame
  const trimGeo = new THREE.BoxGeometry(1.1, 1.1, 0.05);
  const trimMat = new THREE.MeshStandardMaterial({
    color: new THREE.Color(accentHex || '#C9A86A'),
    metalness: 0.72,
    roughness: 0.26,
  });
  const trim = new THREE.Mesh(trimGeo, trimMat);
  group.add(trim);

  if (texture) {
    const faceGeo = new THREE.PlaneGeometry(0.86, 0.86);
    const faceMat = new THREE.MeshStandardMaterial({
      map: texture,
      transparent: true,
      roughness: 0.22,
      metalness: 0.05,
    });
    const front = new THREE.Mesh(faceGeo, faceMat);
    front.position.z = 0.052;
    group.add(front);

    const back = new THREE.Mesh(faceGeo, faceMat);
    back.position.z = -0.052;
    back.rotation.y = Math.PI;
    group.add(back);
  }

  return group;
}

function rasterizeSvgToTexture(svgText, accentHex) {
  return new Promise((resolve) => {
    // Ensure monochrome SVGs without explicit fill stay visible on dark slabs
    let preparedSvg = svgText;
    if (!/fill="/i.test(preparedSvg) && !/style="/i.test(preparedSvg)) {
      preparedSvg = preparedSvg.replace('<svg', `<svg fill="${accentHex || '#F1EEE8'}"`);
    }

    const blob = new Blob([preparedSvg], { type: 'image/svg+xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      const size = 512;
      const canvas = document.createElement('canvas');
      canvas.width = size;
      canvas.height = size;
      const ctx = canvas.getContext('2d');
      ctx.clearRect(0, 0, size, size);

      // Soft radial gallery backlight behind dark-stroked marks
      const grad = ctx.createRadialGradient(size / 2, size / 2, 40, size / 2, size / 2, size / 2);
      grad.addColorStop(0, 'rgba(241, 238, 232, 0.14)');
      grad.addColorStop(1, 'rgba(241, 238, 232, 0.0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, size, size);

      const pad = 44;
      const avail = size - pad * 2;
      const aspect = (img.naturalWidth || 1) / (img.naturalHeight || 1);
      let w = avail;
      let h = avail;
      if (aspect > 1) {
        h = avail / aspect;
      } else {
        w = avail * aspect;
      }
      ctx.drawImage(img, (size - w) / 2, (size - h) / 2, w, h);

      URL.revokeObjectURL(url);
      const texture = new THREE.CanvasTexture(canvas);
      texture.colorSpace = THREE.SRGBColorSpace;
      texture.anisotropy = 4;
      texture.userData = { cached: true };
      resolve(texture);
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      resolve(null);
    };
    img.src = url;
  });
}

function buildFallbackMonolith(accentHex) {
  const geo = new THREE.OctahedronGeometry(0.45, 0);
  const mat = new THREE.MeshStandardMaterial({
    color: new THREE.Color(accentHex || '#C9A86A'),
    metalness: 0.7,
    roughness: 0.2,
  });
  const mesh = new THREE.Mesh(geo, mat);
  mesh.castShadow = true;
  return mesh;
}

/**
 * Generates a high-contrast museum nameplate texture for a pedestal plaque.
 */
export function createPlaqueTexture(title, owner, language, stars, isDemo) {
  const canvas = document.createElement('canvas');
  canvas.width = 512;
  canvas.height = 192;
  const ctx = canvas.getContext('2d');

  // Deep brushed obsidian plate
  ctx.fillStyle = '#14171E';
  ctx.fillRect(0, 0, canvas.width, canvas.height);

  // Brass border
  ctx.strokeStyle = '#C9A86A';
  ctx.lineWidth = 4;
  ctx.strokeRect(8, 8, canvas.width - 16, canvas.height - 16);

  // Language & Demo indicator
  ctx.fillStyle = '#C9A86A';
  ctx.font = '600 18px "IBM Plex Mono", monospace';
  const badge = `${(language || 'CODE').toUpperCase()}${isDemo ? ' · DEMO' : ''}`;
  ctx.fillText(badge, 28, 46);

  // Project title
  ctx.fillStyle = '#F1EEE8';
  ctx.font = '600 34px Georgia, serif';
  const truncatedTitle = title.length > 22 ? `${title.slice(0, 21)}…` : title;
  ctx.fillText(truncatedTitle, 28, 98);

  // Owner & stars
  ctx.fillStyle = '#A7A9B3';
  ctx.font = '400 20px Inter, system-ui, sans-serif';
  const meta = `${owner}  ·  ★ ${formatCompact(stars)}`;
  ctx.fillText(meta, 28, 146);

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}

/**
 * Generates an illuminated architectural wall sign texture for a museum room.
 */
export function createRoomSignTexture(title, subtitle) {
  const canvas = document.createElement('canvas');
  canvas.width = 1024;
  canvas.height = 220;
  const ctx = canvas.getContext('2d');

  ctx.fillStyle = '#13151B';
  ctx.fillRect(0, 0, canvas.width, canvas.height);

  ctx.strokeStyle = 'rgba(201, 168, 106, 0.55)';
  ctx.lineWidth = 3;
  ctx.strokeRect(10, 10, canvas.width - 20, canvas.height - 20);

  ctx.fillStyle = '#C9A86A';
  ctx.font = '600 20px "IBM Plex Mono", monospace';
  ctx.textAlign = 'center';
  ctx.fillText('CODE MUSEUM · GALLERY WING', canvas.width / 2, 56);

  ctx.fillStyle = '#F1EEE8';
  ctx.font = '600 58px Georgia, serif';
  ctx.fillText(title.toUpperCase(), canvas.width / 2, 128);

  ctx.fillStyle = '#A7A9B3';
  ctx.font = '400 22px Inter, system-ui, sans-serif';
  ctx.fillText(subtitle, canvas.width / 2, 176);

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}

function formatCompact(n) {
  const num = Number(n || 0);
  if (num >= 1000) {
    return `${(num / 1000).toFixed(1)}k`;
  }
  return String(num);
}

export function clearAssetCaches() {
  for (const tex of textureCache.values()) {
    tex.dispose();
  }
  textureCache.clear();
}

/**
 * Generates a subtle architectural terrazzo/stone tile texture for the gallery floor.
 */
export function createFloorTexture() {
  const size = 512;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');

  ctx.fillStyle = '#13151b';
  ctx.fillRect(0, 0, size, size);

  // Subtle marble grain variation
  for (let i = 0; i < 650; i++) {
    const x = (i * 73) % size;
    const y = (i * 137) % size;
    const r = 1 + (i % 3);
    ctx.fillStyle = i % 2 === 0 ? 'rgba(255,255,255,0.018)' : 'rgba(201,168,106,0.014)';
    ctx.fillRect(x, y, r * 3, r);
  }

  // Architectural stone slab joints
  ctx.strokeStyle = 'rgba(201, 168, 106, 0.11)';
  ctx.lineWidth = 1.5;
  ctx.strokeRect(1, 1, size - 2, size - 2);
  ctx.strokeStyle = 'rgba(241, 238, 232, 0.05)';
  ctx.beginPath();
  ctx.moveTo(size / 2, 0);
  ctx.lineTo(size / 2, size);
  ctx.moveTo(0, size / 2);
  ctx.lineTo(size, size / 2);
  ctx.stroke();

  const texture = new THREE.CanvasTexture(canvas);
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.repeat.set(8, 8);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}

/**
 * Generates a glowing holographic repository code card mounted behind each pedestal.
 */
export function createCodeCardTexture(project, accentHex = '#C9A86A') {
  const canvas = document.createElement('canvas');
  canvas.width = 512;
  canvas.height = 320;
  const ctx = canvas.getContext('2d');

  // Deep translucent glass card
  ctx.fillStyle = '#0d0f14';
  ctx.fillRect(0, 0, 512, 320);

  // Header bar
  ctx.fillStyle = '#161922';
  ctx.fillRect(0, 0, 512, 48);

  // Window dots
  ['#C9A86A', '#568BFF', '#65B891'].forEach((c, i) => {
    ctx.fillStyle = c;
    ctx.beginPath();
    ctx.arc(24 + i * 18, 24, 5, 0, Math.PI * 2);
    ctx.fill();
  });

  ctx.fillStyle = '#A7A9B3';
  ctx.font = '500 15px "IBM Plex Mono", monospace';
  ctx.fillText(`${project.owner}/${project.name}`.slice(0, 34), 86, 29);

  // Gold accent border
  ctx.strokeStyle = accentHex;
  ctx.lineWidth = 3;
  ctx.strokeRect(4, 4, 504, 312);

  // Stylized repository metadata as code
  const lang = project.primary_language || 'Software';
  const branch = project.default_branch || 'main';
  const license = project.license || 'Public';
  const lines = [
    [`exhibit `, `"${project.name.slice(0, 22)}"`, ` {`],
    [`  owner:    `, `"@${project.owner.slice(0, 20)}"`, `,`],
    [`  language: `, `"${lang}"`, `,`],
    [`  branch:   `, `"${branch}"`, `,`],
    [`  stars:    `, `${project.stars}`, `,`],
    [`  forks:    `, `${project.forks}`, `,`],
    [`  license:  `, `"${license.slice(0, 18)}"`, `,`],
    [`}`, ``, ``],
  ];

  ctx.font = '400 17px "IBM Plex Mono", monospace';
  lines.forEach(([k, v, tail], idx) => {
    const y = 86 + idx * 27;
    ctx.fillStyle = '#525766';
    ctx.fillText(String(idx + 1).padStart(2, '0'), 18, y);
    ctx.fillStyle = '#A7A9B3';
    ctx.fillText(k, 52, y);
    const kw = ctx.measureText(k).width;
    ctx.fillStyle = idx === 0 ? '#F1EEE8' : idx === 4 || idx === 5 ? '#65B891' : accentHex;
    ctx.fillText(v, 52 + kw, y);
    const vw = ctx.measureText(v).width;
    ctx.fillStyle = '#A7A9B3';
    ctx.fillText(tail, 52 + kw + vw, y);
  });

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}
