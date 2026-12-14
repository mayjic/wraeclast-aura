import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, CircleDot, Spline, Square, X } from "lucide-react";
import type { BootstrapState, SnapshotPayload } from "../types/aura";
import type {
  CropRegion,
  CropRegionPoint,
  CropShape,
  OverlayPlacement,
  Profile,
  SkillAuraConfig,
} from "../types/profile";

export function CropOverlayWindow() {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [snapshot, setSnapshot] = useState<SnapshotPayload | null>(null);
  const [tool, setTool] = useState<CropShape>("rect");
  const [label, setLabel] = useState("Custom Aura");
  const [dragStart, setDragStart] = useState<{ x: number; y: number } | null>(null);
  const [dragEnd, setDragEnd] = useState<{ x: number; y: number } | null>(null);
  const [points, setPoints] = useState<CropRegionPoint[]>([]);
  const canvasRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    document.body.classList.add("transparent-window");
    void (async () => {
      const b = await invoke<BootstrapState>("get_bootstrap_state");
      setBoot(b);
      const snap = await invoke<SnapshotPayload | null>("get_last_snapshot_cmd", {
        manualInsetPx: 5,
      });
      if (snap) {
        setSnapshot(snap);
      } else {
        const fresh = await invoke<SnapshotPayload>("capture_snapshot_cmd", {
          delayMs: 0,
          manualInsetPx: 5,
        });
        setSnapshot(fresh);
      }
    })();
  }, []);

  const activeProfile: Profile | null = boot
    ? boot.profiles.find((p) => p.id === boot.config.activeProfileId) ??
      boot.profiles[0] ??
      null
    : null;

  const handleMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("[data-toolbar]")) return;
    const x = Math.round(e.clientX);
    const y = Math.round(e.clientY);

    if (tool === "points") {
      if (points.length < 6) {
        setPoints((prev) => [...prev, { x, y }]);
      }
      return;
    }

    setDragStart({ x, y });
    setDragEnd({ x, y });
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!dragStart) return;
    setDragEnd({ x: Math.round(e.clientX), y: Math.round(e.clientY) });
  };

  const handleMouseUp = () => {
    if (!dragStart) return;
    setDragStart((prev) => prev);
  };

  const saveDrawnCrop = async () => {
    if (!activeProfile) return;
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    let rx = 0;
    let ry = 0;
    let rw = 64;
    let rh = 64;
    let arcMeta: CropRegion["arc"] = null;
    let pointMeta: CropRegionPoint[] | null = null;

    if (tool === "points") {
      if (points.length === 0) return;
      const xs = points.map((p) => p.x);
      const ys = points.map((p) => p.y);
      rx = Math.max(0, Math.min(...xs) - 12);
      ry = Math.max(0, Math.min(...ys) - 12);
      rw = Math.max(24, Math.max(...xs) - rx + 12);
      rh = Math.max(24, Math.max(...ys) - ry + 12);
      pointMeta = points.map((p) => ({ x: p.x - rx, y: p.y - ry }));
    } else if (dragStart && dragEnd) {
      rx = Math.min(dragStart.x, dragEnd.x);
      ry = Math.min(dragStart.y, dragEnd.y);
      rw = Math.max(16, Math.abs(dragEnd.x - dragStart.x));
      rh = Math.max(16, Math.abs(dragEnd.y - dragStart.y));
      if (tool === "arc") {
        arcMeta = {
          startX: 0,
          startY: rh,
          endX: rw,
          endY: rh,
          controlX: Math.round(rw / 2),
          controlY: 0,
          thickness: Math.max(12, Math.round(rh * 0.3)),
        };
      }
    } else {
      return;
    }

    const cropId = crypto.randomUUID();
    const placementId = crypto.randomUUID();
    const auraId = crypto.randomUUID();

    const crop: CropRegion = {
      id: cropId,
      label: label.trim() || "Custom Aura",
      x: rx,
      y: ry,
      width: rw,
      height: rh,
      shape: tool,
      insetPx: tool === "rect" ? 4 : 0,
      arc: arcMeta,
      points: pointMeta,
      referenceWidth: vw,
      referenceHeight: vh,
    };

    const placement: OverlayPlacement = {
      id: placementId,
      cropRegionId: cropId,
      x: Math.round(vw * 0.45),
      y: Math.round(vh * 0.6),
      width: rw,
      height: rh,
      scale: 1,
      opacity: 1,
      cornerRadius: 6,
      clipShape: "none",
      outlineColor: "#d4af37",
      outlineThickness: 2,
      shadowColor: "#000000",
      shadowSpread: 4,
      arcStraightened: false,
      pointGap: 18,
      rotationDegrees: 0,
      mirrored: false,
      referenceWidth: vw,
      referenceHeight: vh,
    };

    const aura: SkillAuraConfig = {
      id: auraId,
      cropRegionId: cropId,
      placementId,
      mode: "auto_learn",
      learnedCooldownSecs: null,
      manualDurationSecs: 4.0,
      keybind: null,
      cdTextPosition: "center",
      showRadialSwipe: tool === "rect",
      readyGlow: true,
      hideWhenReady: false,
      soundId: "chime",
      soundVolume: 0.7,
      customAsset: null,
    };

    await invoke("save_profile_cmd", {
      profile: {
        ...activeProfile,
        cropRegions: [...activeProfile.cropRegions, crop],
        overlayPlacements: [...activeProfile.overlayPlacements, placement],
        skillAuras: [...activeProfile.skillAuras, aura],
      },
    });
    await invoke("close_crop_editor_cmd");
  };

  const box =
    dragStart && dragEnd
      ? {
          x: Math.min(dragStart.x, dragEnd.x),
          y: Math.min(dragStart.y, dragEnd.y),
          w: Math.abs(dragEnd.x - dragStart.x),
          h: Math.abs(dragEnd.y - dragStart.y),
        }
      : null;

  return (
    <div
      ref={canvasRef}
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      className="relative h-screen w-screen cursor-crosshair select-none overflow-hidden bg-black/75"
    >
      {snapshot && (
        <img
          src={snapshot.imageDataUrl}
          alt="Game Snapshot"
          className="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-55"
        />
      )}

      {/* Floating Reliquary Drawing Toolbar */}
      <div
        data-toolbar
        className="fixed top-4 left-1/2 z-30 flex -translate-x-1/2 items-center gap-2 rounded-lg border border-amber-500/50 bg-[#120e0c]/95 px-3 py-2 shadow-2xl"
      >
        <input
          type="text"
          value={label}
          onChange={(e) => setLabel(e.target.value)}
          className="w-36 rounded border border-amber-500/30 bg-stone-950 px-2 py-1 text-xs text-amber-100"
          placeholder="Aura Label"
        />
        {(
          [
            ["rect", "Rect", Square],
            ["arc", "Arc", Spline],
            ["points", `Points (${points.length}/6)`, CircleDot],
          ] as const
        ).map(([shapeKey, text, Icon]) => (
          <button
            key={shapeKey}
            type="button"
            onClick={() => {
              setTool(shapeKey);
              setDragStart(null);
              setDragEnd(null);
              setPoints([]);
            }}
            className={`flex items-center gap-1 rounded px-2.5 py-1 text-xs font-semibold ${
              tool === shapeKey
                ? "reliquary-btn-primary"
                : "reliquary-btn"
            }`}
          >
            <Icon className="h-3.5 w-3.5" />
            {text}
          </button>
        ))}

        <button
          type="button"
          onClick={saveDrawnCrop}
          className="flex items-center gap-1 rounded border border-emerald-500/60 bg-emerald-900/60 px-3 py-1 text-xs font-bold text-emerald-200 hover:bg-emerald-800/70"
        >
          <Check className="h-3.5 w-3.5" /> Save Aura
        </button>
        <button
          type="button"
          onClick={() => void invoke("close_crop_editor_cmd")}
          className="flex items-center gap-1 rounded border border-red-800/60 bg-red-950/60 px-2.5 py-1 text-xs text-red-200"
        >
          <X className="h-3.5 w-3.5" /> Cancel
        </button>
      </div>

      {/* Active Rect / Arc Preview */}
      {box && box.w > 2 && box.h > 2 && (
        <div
          className="pointer-events-none absolute border-2 border-amber-400 bg-amber-400/15"
          style={{ left: box.x, top: box.y, width: box.w, height: box.h }}
        >
          {tool === "arc" && (
            <svg viewBox={`0 0 ${box.w} ${box.h}`} className="h-full w-full">
              <path
                d={`M 0 ${box.h} Q ${box.w / 2} 0 ${box.w} ${box.h}`}
                fill="none"
                stroke="#facc15"
                strokeWidth="4"
              />
            </svg>
          )}
        </div>
      )}

      {/* Active Points Preview */}
      {points.map((pt, i) => (
        <div
          key={i}
          className="pointer-events-none absolute flex h-5 w-5 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border-2 border-amber-300 bg-amber-500/40 text-[10px] font-bold text-white"
          style={{ left: pt.x, top: pt.y }}
        >
          {i + 1}
        </div>
      ))}
    </div>
  );
}
