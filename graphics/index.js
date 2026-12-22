import { MuseumScene } from './scene/museumScene.js';

let activeScene = null;
let activeContainerId = null;

/**
 * Checks whether the current browser supports WebGL cleanly.
 */
export function isWebGLAvailable() {
  try {
    const canvas = document.createElement('canvas');
    return Boolean(
      window.WebGLRenderingContext &&
      (canvas.getContext('webgl2') || canvas.getContext('webgl'))
    );
  } catch {
    return false;
  }
}

/**
 * Mounts or updates the interactive 3D museum scene inside a container element.
 * Keeps the WebGLRenderer alive across room switches to prevent memory leaks.
 */
export async function mountMuseum(containerId, payloadJson, onSelectCallback) {
  if (!isWebGLAvailable()) {
    return { ok: false, reason: 'webgl-unavailable' };
  }

  const container = document.getElementById(containerId);
  if (!container) {
    return { ok: false, reason: 'container-not-found' };
  }

  let payload;
  try {
    payload = typeof payloadJson === 'string' ? JSON.parse(payloadJson) : payloadJson;
  } catch {
    return { ok: false, reason: 'invalid-payload' };
  }

  if (!activeScene || activeContainerId !== containerId) {
    if (activeScene) {
      activeScene.dispose();
      activeScene = null;
    }
    activeContainerId = containerId;
    activeScene = new MuseumScene(container, {
      quality: payload.quality || 'medium',
      accentColor: payload.accentColor || '#C9A86A',
      onSelectExhibit: (exhibitId) => {
        if (typeof onSelectCallback === 'function') {
          onSelectCallback(exhibitId);
        }
        window.dispatchEvent(
          new CustomEvent('code-museum:select-exhibit', { detail: { exhibitId } })
        );
      },
    });
  }

  await activeScene.setRoomData(
    payload.room || 'main-hall',
    payload.exhibits || [],
    payload.accentColor || '#C9A86A'
  );
  return { ok: true };
}

export function selectExhibit(exhibitId) {
  activeScene?.selectExhibit(exhibitId, false);
}

export function resetCamera() {
  activeScene?.resetCamera();
}

export function setViewMode(mode) {
  activeScene?.setViewMode(mode);
}

export function setQuality(level) {
  activeScene?.setQuality(level);
}

export function toggleFirstPerson(enabled) {
  activeScene?.toggleFirstPerson(enabled);
}

export function disposeMuseum() {
  if (activeScene) {
    activeScene.dispose();
    activeScene = null;
    activeContainerId = null;
  }
}

// Expose a compact, documented global bridge for the Rust/WASM Leptos frontend
window.CodeMuseum3D = {
  isWebGLAvailable,
  mountMuseum,
  selectExhibit,
  resetCamera,
  setViewMode,
  setQuality,
  toggleFirstPerson,
  disposeMuseum,
};
