import type { CooldownState } from "../types/aura";
import type { ClipShape, SkillAuraConfig } from "../types/profile";
import { getClipPathStyle } from "../types/resolution";

interface SkillAuraPreviewProps {
  aura: SkillAuraConfig;
  state?: CooldownState;
  imageUrl?: string | null;
  size?: number;
  clipShape?: ClipShape;
  cornerRadius?: number;
  outlineColor?: string;
  outlineThickness?: number;
}

export function SkillAuraPreview({
  aura,
  state,
  imageUrl,
  size = 64,
  clipShape = "none",
  cornerRadius = 6,
  outlineColor = "#d4af37",
  outlineThickness = 2,
}: SkillAuraPreviewProps) {
  const onCd = state?.onCooldown ?? false;
  const progress = state?.progress ?? 1;
  const remaining = state?.remainingSecs ?? 0;

  if (aura.hideWhenReady && !onCd) {
    return null;
  }

  // SVG radial sweep arc from 12 o'clock clockwise
  const radius = 44;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * Math.max(0, Math.min(1, progress));
  const clipPath = getClipPathStyle(clipShape, cornerRadius);

  return (
    <div className="relative inline-flex flex-col items-center select-none">
      <div
        className="relative overflow-hidden bg-stone-950"
        style={{
          width: size,
          height: size,
          borderRadius: clipShape === "none" ? cornerRadius : undefined,
          clipPath,
          border: `${outlineThickness}px solid ${
            !onCd && aura.readyGlow ? "#facc15" : outlineColor
          }`,
          boxShadow:
            !onCd && aura.readyGlow
              ? "0 0 16px rgba(250, 204, 21, 0.7), inset 0 0 8px rgba(250, 204, 21, 0.4)"
              : "0 4px 12px rgba(0, 0, 0, 0.7)",
        }}
      >
        {imageUrl ? (
          <img
            src={imageUrl}
            alt="Skill Aura"
            className="h-full w-full object-cover"
            style={{ filter: onCd ? "brightness(0.45) saturate(0.7)" : "none" }}
          />
        ) : (
          <div className="flex h-full w-full items-center justify-center bg-gradient-to-br from-stone-800 to-stone-950 text-xs font-bold text-amber-400/70">
            SKILL
          </div>
        )}

        {onCd && aura.showRadialSwipe && (
          <svg
            viewBox="0 0 100 100"
            className="pointer-events-none absolute inset-0 h-full w-full -rotate-90"
          >
            <circle
              cx="50"
              cy="50"
              r={radius}
              fill="none"
              stroke="rgba(12, 10, 9, 0.72)"
              strokeWidth="44"
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
            />
          </svg>
        )}

        {onCd && aura.cdTextPosition === "center" && (
          <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
            <span className="rounded bg-black/55 px-1.5 py-0.5 text-sm font-black tracking-tight text-amber-200 drop-shadow-[0_2px_3px_rgba(0,0,0,0.95)]">
              {remaining >= 10 ? remaining.toFixed(0) : remaining.toFixed(1)}s
            </span>
          </div>
        )}
      </div>

      {onCd && aura.cdTextPosition === "under" && (
        <span className="mt-1 rounded bg-stone-950/90 px-1.5 py-0.5 text-xs font-bold text-amber-300 ring-1 ring-amber-500/40">
          {remaining >= 10 ? remaining.toFixed(0) : remaining.toFixed(1)}s
        </span>
      )}
    </div>
  );
}
