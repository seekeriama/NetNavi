import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { VRMLoaderPlugin, VRMUtils, type VRM } from '@pixiv/three-vrm';
import type { Emotion, Rig } from './rig';

const EXPRESSION: Partial<Record<Emotion, string>> = { happy: 'happy', sad: 'sad', angry: 'angry', surprised: 'surprised' };

export async function loadVrm(data: ArrayBuffer): Promise<Rig> {
  const loader = new GLTFLoader();
  loader.register((parser) => new VRMLoaderPlugin(parser));
  const gltf = await loader.parseAsync(data, '');
  const vrm = gltf.userData.vrm as VRM | undefined;
  if (!vrm) throw new Error('File này không phải model VRM.');
  VRMUtils.rotateVRM0(vrm);
  vrm.scene.traverse((o) => { o.frustumCulled = false; o.castShadow = true; });
  return {
    root: vrm.scene,
    bone: (name) => vrm.humanoid.getNormalizedBoneNode(name),
    setFace(emotion, mouth, blink) {
      const e = vrm.expressionManager;
      if (!e) return;
      for (const [key, name] of Object.entries(EXPRESSION)) e.setValue(name, key === emotion ? 0.75 : 0);
      e.setValue('aa', mouth);
      e.setValue('blink', emotion === 'happy' ? 0 : blink);
    },
    setArmed() {},
    update: (dt) => vrm.update(dt),
    dispose: () => VRMUtils.deepDispose(vrm.scene),
  };
}
