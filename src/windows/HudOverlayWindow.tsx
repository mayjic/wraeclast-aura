import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Lock, ShieldAlert, Sparkles } from "lucide-react";
import type { BootstrapState, HudTickPayload } from "../types/aura";
import type { OverlayPlacement, Profile } from "../types/profile";
import { scalePlacementToViewport } from "../types/resolution";
import { playAuraSound } from "../components/AudioEngine";
import { SkillAuraPreview } from "../components/SkillAuraPreview";

export function HudOverlayWindow() {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [tick, setTick] = useState<HudTickPayload | null>(null);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const dragOffset = useRef<{ dx: number; dy: number }>({ dx: 0, dy: 0 });
  const prevBuffIds = useRef<Set<string>>(new Set());

  const refreshBootstrap = async () => {
    const data = await invoke<BootstrapState>("get_bootstrap_state");
    setBoot(data);
  };

  useEffect(() => {
    document.body.classList.add("transparent-window");
    void refreshBootstrap();

    const u1 = listen("state-updated", () => {
      void refreshBootstrap();
    });
    const u2 = listen<HudTickPayload>("hud-tick", (ev) => {
      const payload = ev.payload;
      setTick(payload);

      // Play chimes for skills that just came off cooldown
      for (const st of payload.skillStates) {
        if (st.justBecameReady && boot) {
          const p =
            boot.profiles.find((x) => x.id === boot.config.activeProfileId) ??
            boot.profiles[0];
          const aura = p?.skillAuras.find((a) => a.id === st.auraId);
          if (aura?.soundId) {
            void playAuraSound(aura.soundId, aura.soundVolume);
          }
        }
      }

      // Play chimes for newly triggered buffs/debuffs
      const nextIds = new Set(payload.activeBuffs.map((b) => b.buffId));
      for (const b of payload.activeBuffs) {
        if (!prevBuffIds.current.has(b.buffId) && b.soundId) {
          void playAuraSound(b.soundId, 0.7);
        }
      }
      prevBuffIds.current = nextIds;
    });

    return () => {
      void u1.then((f) => f());
      void u2.then((f) => f());
    };
  }, [boot]);

  const activeProfile: Profile | null = useMemo(() => {
    if (!boot || boot.profiles.length === 0) return null;
    return (
      boot.profiles.find((p) => p.id === boot.config.activeProfileId) ??
      boot.profiles[0]
    );
  }, [boot]);

  const locked = tick?.locked ?? boot?.config.overlayLocked ?? true;
  const shouldShow = tick?.shouldShow ?? !locked;

  if (!boot || !activeProfile || !shouldShow) {
    return null;
  }

  const vw = window.innerWidth;
  const vh = window.innerHeight;

  const handleMouseDown = (placement: OverlayPlacement, e: React.MouseEvent) => {
    if (locked) return;
    const scaled = scalePlacementToViewport(placement, vw, vh);
    setDraggingId(placement.id);
    dragOffset.current = { dx: e.clientX - scaled.x, dy: e.clientY - scaled.y };
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (locked || !draggingId || !activeProfile) return;
    const snap = 8;
    const nextX = Math.round((e.clientX - dragOffset.current.dx) / snap) * snap;
    const nextY = Math.round((e.clientY - dragOffset.current.dy) / snap) * snap;

    const updated: Profile = {
      ...activeProfile,
      overlayPlacements: activeProfile.overlayPlacements.map((p) =>
        p.id === draggingId
          ? { ...p, x: nextX, y: nextY, referenceWidth: vw, referenceHeight: vh }
          : p,
      ),
    };
    setBoot((prev) =>
      prev
        ? {
            ...prev,
            profiles: prev.profiles.map((p) => (p.id === updated.id ? updated : p)),
          }
        : prev,
    );
  };

  const handleMouseUp = async () => {
    if (!draggingId || !activeProfile) return;
    setDraggingId(null);
    await invoke("save_profile_cmd", { profile: activeProfile });
  };

  return (
    <div
      onMouseMove={handleMouseMove}
      onMouseUp={() => void handleMouseUp()}
      className={`relative h-screen w-screen overflow-hidden ${
        locked ? "pointer-events-none" : "bg-black/25"
      }`}
    >
      {/* Unlocked Grid Lines & Lock Button */}
      {!locked && (
        <>
          <div
            className="pointer-events-none absolute inset-0 opacity-20"
            style={{
              backgroundImage:
                "linear-gradient(to right, #d4af37 1px, transparent 1px), linear-gradient(to bottom, #d4af37 1px, transparent 1px)",
              backgroundSize: "48px 48px",
            }}
          />
          <button
            type="button"
            onClick={() => void invoke("set_overlay_locked_cmd", { locked: true })}
            className="reliquary-btn-primary fixed top-4 left-1/2 z-40 flex -translate-x-1/2 items-center gap-2 rounded px-4 py-2 text-xs shadow-2xl"
          >
            <Lock className="h-3.5 w-3.5" />
            Lock HUD (Enable Click-Through)
          </button>
        </>
      )}

      {/* Skill Auras */}
      {activeProfile.overlayPlacements.map((placement) => {
        const aura = activeProfile.skillAuras.find(
          (a) => a.placementId === placement.id,
        );
        if (!aura) return null;
        const pos = scalePlacementToViewport(placement, vw, vh);
        const state = tick?.skillStates.find((s) => s.auraId === aura.id);
        const frameUrl = tick?.cropFrames[placement.cropRegionId] ?? null;

        return (
          <div
            key={placement.id}
            onMouseDown={(e) => handleMouseDown(placement, e)}
            style={{
              position: "absolute",
              left: pos.x,
              top: pos.y,
              opacity: placement.opacity,
              cursor: locked ? "default" : "move",
            }}
          >
            <SkillAuraPreview
              aura={aura}
              state={state}
              imageUrl={frameUrl}
              size={pos.width}
              clipShape={placement.clipShape}
              cornerRadius={placement.cornerRadius}
              outlineColor={placement.outlineColor}
              outlineThickness={placement.outlineThickness}
            />
          </div>
        );
      })}

      {/* Active Global Buff / Debuff Alerts */}
      {tick && tick.activeBuffs.length > 0 && (
        <div className="pointer-events-none fixed top-20 left-1/2 flex -translate-x-1/2 flex-wrap gap-2">
          {tick.activeBuffs.map((b) => (
            <div
              key={`${b.buffId}-${b.slotIndex}`}
              className="flex items-center gap-1.5 rounded border bg-stone-950/90 px-3 py-1.5 text-xs font-bold shadow-lg"
              style={{
                borderColor: b.glowColor,
                color: b.glowColor,
                boxShadow: `0 0 14px ${b.glowColor}55`,
              }}
            >
              {b.category === "debuff" ? (
                <ShieldAlert className="h-4 w-4" />
              ) : (
                <Sparkles className="h-4 w-4" />
              )}
              {b.name}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
