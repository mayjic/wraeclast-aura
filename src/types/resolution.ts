import type { ClipShape, OverlayPlacement } from "./profile";

/**
 * Scales a placement's size and position proportionally to current viewport height (H),
 * matching PoE 2's height-based HUD scaling across 1080p, 1440p, 4K, and Ultrawide.
 */
export function scalePlacementToViewport(
  placement: OverlayPlacement,
  viewportW: number,
  viewportH: number,
): { x: number; y: number; width: number; height: number } {
  const refH = Math.max(1, placement.referenceHeight || 1080);
  const refW = Math.max(1, placement.referenceWidth || 1920);
  const hScale = viewportH / refH;

  // Keep relative center-horizontal offset if aspect ratio widens (Ultrawide)
  const relX = placement.x / refW;
  const x = Math.round(relX * viewportW);
  const y = Math.round(placement.y * hScale);
  const width = Math.max(16, Math.round(placement.width * placement.scale * hScale));
  const height = Math.max(16, Math.round(placement.height * placement.scale * hScale));

  return { x, y, width, height };
}

export function getClipPathStyle(shape: ClipShape, cornerRadius: number): string | undefined {
  switch (shape) {
    case "circle":
      return "circle(50% at 50% 50%)";
    case "shield":
      return "polygon(10% 4%, 90% 4%, 94% 58%, 50% 98%, 6% 58%)";
    case "octagon":
      return "polygon(28% 0%, 72% 0%, 100% 28%, 100% 72%, 72% 100%, 28% 100%, 0% 72%, 0% 28%)";
    case "none":
    default:
      return cornerRadius > 0 ? undefined : undefined;
  }
}
