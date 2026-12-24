import type { Object3D } from 'three';

export const EMOTIONS = ['neutral', 'happy', 'sad', 'angry', 'surprised', 'thinking'] as const;
export type Emotion = (typeof EMOTIONS)[number];

export type BoneName =
  | 'hips' | 'spine' | 'chest' | 'neck' | 'head'
  | 'leftUpperArm' | 'leftLowerArm' | 'leftHand' | 'rightUpperArm' | 'rightLowerArm' | 'rightHand'
  | 'leftUpperLeg' | 'leftLowerLeg' | 'leftFoot' | 'rightUpperLeg' | 'rightLowerLeg' | 'rightFoot';

/** Bộ xương T-pose, mặt hướng +Z, tay trái về +X (quy ước VRM 1.0). */
export interface Rig {
  root: Object3D;
  bone(name: BoneName): Object3D | null;
  setFace(emotion: Emotion, mouth: number, blink: number): void;
  setArmed(armed: boolean): void;
  update(dt: number, time: number): void;
  dispose(): void;
}
