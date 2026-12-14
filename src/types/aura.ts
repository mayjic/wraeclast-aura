import type { AppConfig, ExternalAssets, Profile } from "./profile";

export interface WindowBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PoeWindowState {
  running: boolean;
  focused: boolean;
  processName: string | null;
  windowTitle: string | null;
  bounds: WindowBounds | null;
}

export interface ClientLogState {
  currentZone: string | null;
  inHideoutOrTown: boolean;
  detectedCharacter: string | null;
}

export interface DetectedSkillSlot {
  index: number;
  label: string;
  x: number;
  y: number;
  width: number;
  height: number;
  insetPx: number;
  confidence: number;
}

export interface GridDetectionResult {
  referenceWidth: number;
  referenceHeight: number;
  recommendedInsetPx: number;
  slots: DetectedSkillSlot[];
}

export interface SnapshotPayload {
  imageDataUrl: string;
  grid: GridDetectionResult;
}

export interface CooldownState {
  auraId: string;
  onCooldown: boolean;
  remainingSecs: number;
  totalSecs: number;
  progress: number;
  learnedSecs: number | null;
  justBecameReady: boolean;
}

export interface BuffRule {
  id: string;
  name: string;
  category: "debuff" | "buff";
  phashHex: string;
  maxDistance: number;
  soundId: string | null;
  glowColor: string;
  customAsset: string | null;
  learnedImageDataUrl: string | null;
  isSeed: boolean;
}

export interface ActiveBuffAlert {
  buffId: string;
  name: string;
  category: "debuff" | "buff";
  glowColor: string;
  soundId: string | null;
  customAsset: string | null;
  slotIndex: number;
  distance: number;
}

export interface BuffStripPreview {
  stripDataUrl: string;
  slots: string[];
}

export interface HudTickPayload {
  shouldShow: boolean;
  locked: boolean;
  poeState: PoeWindowState;
  clientLog: ClientLogState;
  skillStates: CooldownState[];
  cropFrames: Record<string, string>;
  activeBuffs: ActiveBuffAlert[];
}

export interface BootstrapState {
  config: AppConfig;
  profiles: Profile[];
  buffDb: BuffRule[];
  externalAssets: ExternalAssets;
  poeState: PoeWindowState;
  clientLog: ClientLogState;
  screenWidth: number;
  screenHeight: number;
  hudEnabled: boolean;
}
