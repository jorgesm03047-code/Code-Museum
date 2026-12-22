import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';

export class CameraController {
  constructor(camera, domElement, reducedMotion = false) {
    this.camera = camera;
    this.domElement = domElement;
    this.reducedMotion = reducedMotion;

    this.orbit = new OrbitControls(camera, domElement);
    this.orbit.enableDamping = true;
    this.orbit.dampingFactor = 0.065;
    this.orbit.maxPolarAngle = Math.PI * 0.475;
    this.orbit.minPolarAngle = 0.22;
    this.orbit.minDistance = 2.6;
    this.orbit.maxDistance = 20.5;
    this.orbit.panSpeed = 0.7;

    this.defaultPos = new THREE.Vector3(0, 6.2, 12.6);
    this.defaultTarget = new THREE.Vector3(0, 1.8, -1.2);

    this.transition = null;
    this.firstPerson = false;
    this.keys = new Set();
    this.yaw = 0;
    this.pitch = -0.06;
    this.isDraggingFp = false;
    this.lastPointer = { x: 0, y: 0 };
    this.bounds = { halfW: 9.5, halfD: 9.0 };

    this._onKeyDown = (e) => {
      if (!this.firstPerson) return;
      if (['KeyW', 'KeyA', 'KeyS', 'KeyD', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.code)) {
        this.keys.add(e.code);
      }
    };
    this._onKeyUp = (e) => {
      this.keys.delete(e.code);
    };
    this._onPointerDown = (e) => {
      if (!this.firstPerson) return;
      this.isDraggingFp = true;
      this.lastPointer = { x: e.clientX, y: e.clientY };
    };
    this._onPointerMove = (e) => {
      if (!this.firstPerson || !this.isDraggingFp) return;
      const dx = e.clientX - this.lastPointer.x;
      const dy = e.clientY - this.lastPointer.y;
      this.lastPointer = { x: e.clientX, y: e.clientY };
      this.yaw -= dx * 0.004;
      this.pitch = Math.max(-0.55, Math.min(0.45, this.pitch - dy * 0.003));
      this._applyFirstPersonLook();
    };
    this._onPointerUp = () => {
      this.isDraggingFp = false;
    };

    window.addEventListener('keydown', this._onKeyDown);
    window.addEventListener('keyup', this._onKeyUp);
    domElement.addEventListener('pointerdown', this._onPointerDown);
    window.addEventListener('pointermove', this._onPointerMove);
    window.addEventListener('pointerup', this._onPointerUp);
  }

  setRoomDefaults(posArr, targetArr, bounds) {
    this.defaultPos.set(posArr[0], posArr[1], posArr[2]);
    this.defaultTarget.set(targetArr[0], targetArr[1], targetArr[2]);
    if (bounds) {
      this.bounds = {
        halfW: Math.max(6, bounds.width / 2 - 1.8),
        halfD: Math.max(6, bounds.depth / 2 - 1.8),
      };
    }
    this.animateTo(this.defaultPos, this.defaultTarget, 0.75);
  }

  focusExhibit(worldPos) {
    this.setFirstPerson(false);
    const target = new THREE.Vector3(worldPos.x, worldPos.y + 1.95, worldPos.z);
    // Position camera cleanly in front of the pedestal looking slightly downward
    const offset = new THREE.Vector3(0.45, 0.75, 3.65);
    const dest = target.clone().add(offset);
    this.animateTo(dest, target, 0.75);
  }

  reset() {
    this.setFirstPerson(false);
    this.animateTo(this.defaultPos, this.defaultTarget, 0.7);
  }

  setViewMode(mode, selectedWorldPos) {
    if (mode === 'exhibit' && selectedWorldPos) {
      this.focusExhibit(selectedWorldPos);
    } else {
      this.reset();
    }
  }

  setFirstPerson(enabled) {
    this.firstPerson = Boolean(enabled);
    this.orbit.enabled = !this.firstPerson;
    this.keys.clear();
    this.transition = null;
    if (this.firstPerson) {
      this.camera.position.set(0, 1.72, Math.min(7.5, this.bounds.halfD - 0.5));
      this.yaw = 0;
      this.pitch = -0.04;
      this._applyFirstPersonLook();
    }
  }

  _applyFirstPersonLook() {
    const dir = new THREE.Vector3(
      -Math.sin(this.yaw) * Math.cos(this.pitch),
      Math.sin(this.pitch),
      -Math.cos(this.yaw) * Math.cos(this.pitch)
    );
    const lookTarget = this.camera.position.clone().add(dir);
    this.camera.lookAt(lookTarget);
  }

  animateTo(destPos, destTarget, durationSec = 0.75) {
    if (this.reducedMotion || durationSec <= 0) {
      this.camera.position.copy(destPos);
      this.orbit.target.copy(destTarget);
      this.orbit.update();
      this.transition = null;
      return;
    }

    this.transition = {
      startPos: this.camera.position.clone(),
      startTarget: this.orbit.target.clone(),
      destPos: destPos.clone(),
      destTarget: destTarget.clone(),
      elapsed: 0,
      duration: durationSec,
    };
  }

  update(dt) {
    if (this.transition) {
      this.transition.elapsed += dt;
      const t = Math.min(1, this.transition.elapsed / this.transition.duration);
      const ease = 1 - Math.pow(1 - t, 3);
      this.camera.position.lerpVectors(this.transition.startPos, this.transition.destPos, ease);
      this.orbit.target.lerpVectors(this.transition.startTarget, this.transition.destTarget, ease);
      if (t >= 1) {
        this.transition = null;
      }
    }

    if (this.firstPerson) {
      const speed = 4.6 * dt;
      const forward = new THREE.Vector3(-Math.sin(this.yaw), 0, -Math.cos(this.yaw));
      const right = new THREE.Vector3(Math.cos(this.yaw), 0, -Math.sin(this.yaw));
      if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) {
        this.camera.position.addScaledVector(forward, speed);
      }
      if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) {
        this.camera.position.addScaledVector(forward, -speed);
      }
      if (this.keys.has('KeyD') || this.keys.has('ArrowRight')) {
        this.camera.position.addScaledVector(right, speed);
      }
      if (this.keys.has('KeyA') || this.keys.has('ArrowLeft')) {
        this.camera.position.addScaledVector(right, -speed);
      }
      this.camera.position.x = Math.max(-this.bounds.halfW, Math.min(this.bounds.halfW, this.camera.position.x));
      this.camera.position.z = Math.max(-this.bounds.halfD, Math.min(this.bounds.halfD, this.camera.position.z));
      this.camera.position.y = 1.72;
      this._applyFirstPersonLook();
    } else {
      this.orbit.update();
    }
  }

  dispose() {
    window.removeEventListener('keydown', this._onKeyDown);
    window.removeEventListener('keyup', this._onKeyUp);
    this.domElement.removeEventListener('pointerdown', this._onPointerDown);
    window.removeEventListener('pointermove', this._onPointerMove);
    window.removeEventListener('pointerup', this._onPointerUp);
    this.orbit.dispose();
  }
}
