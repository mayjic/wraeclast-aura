export interface NormalizedRect {
  xRatio: number;
  yRatio: number;
  widthHRatio: number;
  heightHRatio: number;
}

export interface AppConfig {
  activeProfileId: string | null;
  overlayLocked: boolean;
  clientTxtPath: string | null;
  hideInHideout: boolean;
  profileSwitchHotkey: string;
  globalBuffStrip: NormalizedRect;
  dataDirOverride: string | null;
}

export interface CropRegionArc {
  startX: number;
  startY: number;
  endX: number;
  endY: number;
  controlX: number;
  controlY: number;
  thickness: number;
}

export interface CropRegionPoint {
  x: number;
  y: number;
}

export type CropShape = "rect" | "arc" | "points";

export interface CropRegion {
  id: string;
  label: string;
  x: number;
  y: number;
  width: number;
  height: number;
  shape: CropShape;
  insetPx: number;
  arc: CropRegionArc | null;
  points: CropRegionPoint[] | null;
  referenceWidth: number;
  referenceHeight: number;
}

export type ClipShape = "none" | "circle" | "shield" | "octagon";

export interface OverlayPlacement {
  id: string;
  cropRegionId: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scale: number;
  opacity: number;
  cornerRadius: number;
  clipShape: ClipShape;
  outlineColor: string;
  outlineThickness: number;
  shadowColor: string;
  shadowSpread: number;
  arcStraightened: boolean;
  pointGap: number;
  rotationDegrees: number;
  mirrored: boolean;
  referenceWidth: number;
  referenceHeight: number;
}

export interface SkillAuraConfig {
  id: string;
  cropRegionId: string;
  placementId: string;
  mode: "auto_learn" | "keybind";
  learnedCooldownSecs: number | null;
  manualDurationSecs: number;
  keybind: string | null;
  cdTextPosition: "center" | "under" | "none";
  showRadialSwipe: boolean;
  readyGlow: boolean;
  hideWhenReady: boolean;
  soundId: string | null;
  soundVolume: number;
  customAsset: string | null;
}

export interface Profile {
  id: string;
  name: string;
  characterName: string | null;
  targetFps: number;
  referenceWidth: number;
  referenceHeight: number;
  cropRegions: CropRegion[];
  overlayPlacements: OverlayPlacement[];
  skillAuras: SkillAuraConfig[];
  disabledBuffIds: string[];
  createdAt: string;
  updatedAt: string;
}

export interface ExternalAssets {
  dataDir: string;
  sounds: string[];
  assets: string[];
}
