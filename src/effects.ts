import * as THREE from 'three';

interface Live { left: number; life: number; step: (k: number, dt: number) => void; end: () => void }

/** Vệt chém: vành khuyên thuôn hai đầu, mép ngoài trắng, mép trong theo màu. */
function crescent(color: number) {
  const N = 40;
  const tint = new THREE.Color(color);
  const at: number[] = [], rgba: number[] = [], index: number[] = [];
  for (let i = 0; i <= N; i++) {
    const u = i / N, a = Math.PI * (1.08 - 1.16 * u), thick = Math.sin(Math.PI * u) ** 0.7;
    for (const [r, c, alpha] of [[1 - 0.5 * thick, tint, 0], [1 - 0.2 * thick, tint, 0.95], [1, new THREE.Color(0xffffff), 1]] as const) {
      at.push(Math.cos(a) * r, Math.sin(a) * r, 0);
      rgba.push(c.r, c.g, c.b, alpha);
    }
    if (i < N) for (const k of [0, 1]) {
      const p = i * 3 + k;
      index.push(p, p + 3, p + 1, p + 1, p + 3, p + 4);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(at, 3));
  g.setAttribute('color', new THREE.Float32BufferAttribute(rgba, 4));
  g.setIndex(index);
  return g;
}

/** Hiệu ứng ngắn trong trận: vệt chém, tia lửa, tia sáng, số sát thương. */
export class Effects {
  readonly root = new THREE.Group();
  private live: Live[] = [];
  private readonly blue = crescent(0x37a6ff);
  private readonly gold = crescent(0xffb21f);
  private readonly bit = new THREE.BoxGeometry(1, 1, 1);

  constructor(private readonly camera: THREE.Camera) {}

  update(dt: number) {
    this.live = this.live.filter((e) => {
      e.left -= dt;
      if (e.left <= 0) { e.end(); return false; }
      e.step(1 - e.left / e.life, dt);
      return true;
    });
  }

  clear() {
    this.live.forEach((e) => e.end());
    this.live = [];
  }

  slash(at: THREE.Vector3, step: number, big = false) {
    const last = step === 3 || big;
    const geometry = (last ? this.gold : this.blue).clone();
    const material = new THREE.MeshBasicMaterial({ vertexColors: true, transparent: true, side: THREE.DoubleSide, depthTest: false, depthWrite: false });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.renderOrder = 5;
    mesh.position.copy(at);
    const size = big ? 1.7 : last ? 1.35 : 0.95;
    const count = geometry.index!.count;
    this.add(mesh, 0.34, (k) => {
      mesh.quaternion.copy(this.camera.quaternion);
      mesh.rotateZ(last ? Math.PI * 0.06 : step === 1 ? -0.75 : 0.75);
      mesh.scale.set(size * (step === 2 ? -1 : 1) * (1 + k * 0.15), size * (last ? 0.62 : 0.85) * (1 + k * 0.15), 1);
      // Quét ra trong 40% đầu, rồi đuôi thu lại theo.
      const head = Math.min(1, k / 0.4), tail = Math.max(0, (k - 0.45) / 0.55);
      const from = Math.floor((tail * count) / 12) * 12;
      geometry.setDrawRange(from, Math.floor((head * count) / 12) * 12 - from);
      material.opacity = 1 - tail * 0.6;
    }, () => { geometry.dispose(); material.dispose(); });
  }

  sparks(at: THREE.Vector3, color: number, count: number, speed = 3) {
    for (let i = 0; i < count; i++) {
      const material = new THREE.MeshBasicMaterial({ color: i % 3 ? color : 0xffffff });
      const mesh = new THREE.Mesh(this.bit, material);
      mesh.position.copy(at);
      const v = new THREE.Vector3().randomDirection().multiplyScalar(speed * (0.5 + Math.random() * 0.7));
      v.y = Math.abs(v.y);
      const size = 0.035 + Math.random() * 0.045;
      this.add(mesh, 0.3 + Math.random() * 0.25, (k, dt) => {
        v.y -= 7 * dt;
        mesh.position.addScaledVector(v, dt);
        mesh.lookAt(mesh.position.clone().add(v));
        mesh.scale.set(size * (1 - k), size * (1 - k), size * 3 * (1 - k));
      }, () => material.dispose());
    }
  }

  beam(from: THREE.Vector3, to: THREE.Vector3, color: string, width: number) {
    const material = new THREE.MeshBasicMaterial({ color, transparent: true, depthWrite: false });
    const core = new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, depthWrite: false });
    const g = new THREE.Group();
    g.add(new THREE.Mesh(this.bit, material), new THREE.Mesh(this.bit, core));
    g.children[1].scale.set(0.45, 0.45, 1.01);
    g.position.lerpVectors(from, to, 0.5);
    g.lookAt(to);
    const length = from.distanceTo(to);
    this.add(g, 0.38, (k) => {
      g.scale.set(width * (1 - k), width * (1 - k), length);
      material.opacity = core.opacity = 1 - k * 0.5;
    }, () => { material.dispose(); core.dispose(); });
  }

  text(at: THREE.Vector3, words: string, color: string, size = 1) {
    const canvas = Object.assign(document.createElement('canvas'), { width: 512, height: 128 });
    const g = canvas.getContext('2d')!;
    g.font = "700 88px 'Be Vietnam Pro', sans-serif";
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.lineJoin = 'round';
    g.lineWidth = 18;
    g.strokeStyle = '#0b1a45';
    g.strokeText(words, 256, 66, 490);
    g.fillStyle = color;
    g.fillText(words, 256, 66, 490);
    const map = new THREE.CanvasTexture(canvas);
    map.colorSpace = THREE.SRGBColorSpace;
    const material = new THREE.SpriteMaterial({ map, depthTest: false, transparent: true });
    const sprite = new THREE.Sprite(material);
    sprite.renderOrder = 6;
    const from = at.clone().add(new THREE.Vector3((Math.random() - 0.5) * 0.3, 0, 0));
    this.add(sprite, 0.8, (k) => {
      sprite.position.copy(from).y += 0.5 * (1 - (1 - k) ** 3);
      const s = size * (1 + Math.max(0, 0.18 - k) * 3);
      sprite.scale.set(1.36 * s, 0.34 * s, 1);
      material.opacity = Math.min(1, (1 - k) * 3);
    }, () => { map.dispose(); material.dispose(); });
  }

  private add(object: THREE.Object3D, life: number, step: Live['step'], dispose: () => void) {
    this.root.add(object);
    step(0, 0);
    this.live.push({ left: life, life, step, end: () => { this.root.remove(object); dispose(); } });
  }
}
