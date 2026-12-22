/**
 * Computes intentional architectural placement coordinates for exhibits inside a gallery room.
 * Ensures clear sightlines, generous walkways, and a focal centerpiece in Main Hall.
 */
export function computeRoomLayout(roomId, exhibits) {
  const count = exhibits.length;
  const placements = [];

  if (count === 0) {
    return { placements, bounds: { width: 22, depth: 20 } };
  }

  // Main Hall features a central hero rotunda pedestal + curved flanking gallery arc
  if (roomId === 'main-hall' && count >= 1) {
    placements.push({
      exhibit: exhibits[0],
      x: 0,
      z: -1.2,
      rotationY: 0,
      isCenterpiece: true,
    });

    const flanking = exhibits.slice(1);
    const radiusX = 6.2;
    const radiusZ = 4.6;
    const total = flanking.length;
    for (let i = 0; i < total; i++) {
      const t = total === 1 ? 0.5 : i / (total - 1);
      const angle = Math.PI * 0.16 + t * Math.PI * 0.68;
      const x = Math.cos(angle) * radiusX;
      const z = -1.2 - Math.sin(angle) * radiusZ * 0.55 + (i % 2 === 0 ? 1.8 : 0.4);
      placements.push({
        exhibit: flanking[i],
        x,
        z,
        rotationY: Math.atan2(-x, 5.5 - z) * 0.55,
        isCenterpiece: false,
      });
    }

    return {
      placements,
      bounds: { width: 24, depth: 22 },
    };
  }

  // Gallery wings use a structured double-colonade exhibition layout
  const cols = Math.min(4, Math.max(2, Math.ceil(Math.sqrt(count))));
  const spacingX = 4.4;
  const spacingZ = 4.8;
  const rows = Math.ceil(count / cols);

  for (let i = 0; i < count; i++) {
    const row = Math.floor(i / cols);
    const col = i % cols;
    const rowItems = row === rows - 1 ? count - row * cols : cols;
    const x = (col - (rowItems - 1) / 2) * spacingX;
    const z = (row - (rows - 1) / 2) * spacingZ - 1.0;
    placements.push({
      exhibit: exhibits[i],
      x,
      z,
      rotationY: Math.atan2(-x, 7.5 - z) * 0.25,
      isCenterpiece: i === 0 && count <= 3,
    });
  }

  const width = Math.max(22, cols * spacingX + 9);
  const depth = Math.max(20, rows * spacingZ + 11);

  return { placements, bounds: { width, depth } };
}

export const ROOM_METADATA = {
  'main-hall': {
    title: 'Main Hall',
    subtitle: 'Curated Landmarks & Museum Rotunda',
    overviewPos: [0, 6.2, 12.6],
    overviewTarget: [0, 1.8, -1.2],
  },
  'language-gallery': {
    title: 'Language Gallery',
    subtitle: 'Programming Languages & Core Compilers',
    overviewPos: [0, 5.8, 11.8],
    overviewTarget: [0, 1.7, -1.0],
  },
  'framework-hall': {
    title: 'Framework Hall',
    subtitle: 'Web Frameworks, Runtimes & Toolchains',
    overviewPos: [0, 5.8, 11.8],
    overviewTarget: [0, 1.7, -1.0],
  },
  'featured-collection': {
    title: 'Featured Collection',
    subtitle: 'Curator Selections & Signature Works',
    overviewPos: [0, 6.0, 12.2],
    overviewTarget: [0, 1.8, -1.0],
  },
  'experimental-wing': {
    title: 'Experimental Wing',
    subtitle: 'Interactive Prototypes & Future Installations',
    overviewPos: [0, 5.6, 11.4],
    overviewTarget: [0, 1.6, -1.0],
  },
};
