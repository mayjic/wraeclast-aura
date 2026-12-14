import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Camera,
  Copy,
  Download,
  Eye,
  EyeOff,
  FolderOpen,
  Lock,
  PencilRuler,
  Plus,
  RefreshCw,
  Trash2,
  Unlock,
  Upload,
  Volume2,
} from "lucide-react";
import type { BootstrapState, DetectedSkillSlot, SnapshotPayload } from "../types/aura";
import type {
  ClipShape,
  CropRegion,
  OverlayPlacement,
  Profile,
  SkillAuraConfig,
} from "../types/profile";
import { BUILTIN_SOUNDS, playAuraSound } from "../components/AudioEngine";
import { SkillAuraPreview } from "../components/SkillAuraPreview";
import { BuffDbPanel } from "../components/BuffDbPanel";

type MainTab = "scan" | "auras" | "buffs" | "profiles";

export function MainWindow() {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [tab, setTab] = useState<MainTab>("scan");
  const [snapshot, setSnapshot] = useState<SnapshotPayload | null>(null);
  const [countdown, setCountdown] = useState<number>(0);
  const [insetPx, setInsetPx] = useState<number>(5);
  const [selectedAuraId, setSelectedAuraId] = useState<string | null>(null);
  const [importText, setImportText] = useState("");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const refreshBootstrap = async () => {
    const data = await invoke<BootstrapState>("get_bootstrap_state");
    setBoot(data);
    if (data.profiles.length > 0 && !selectedAuraId) {
      const p =
        data.profiles.find((item) => item.id === data.config.activeProfileId) ??
        data.profiles[0];
      if (p.skillAuras.length > 0) {
        setSelectedAuraId(p.skillAuras[0].id);
      }
    }
  };

  useEffect(() => {
    void refreshBootstrap();
    const unlistenPromise = listen("state-updated", () => {
      void refreshBootstrap();
    });
    return () => {
      void unlistenPromise.then((u) => u());
    };
  }, []);

  const activeProfile: Profile | null = useMemo(() => {
    if (!boot || boot.profiles.length === 0) return null;
    return (
      boot.profiles.find((p) => p.id === boot.config.activeProfileId) ??
      boot.profiles[0]
    );
  }, [boot]);

  const updateConfig = async (next: BootstrapState["config"]) => {
    const saved = await invoke<BootstrapState["config"]>("save_app_config", {
      config: next,
    });
    setBoot((prev) => (prev ? { ...prev, config: saved } : prev));
  };

  const updateProfile = async (next: Profile) => {
    const saved = await invoke<Profile>("save_profile_cmd", { profile: next });
    setBoot((prev) =>
      prev
        ? {
            ...prev,
            profiles: prev.profiles.map((p) => (p.id === saved.id ? saved : p)),
          }
        : prev,
    );
  };

  const handleDelayedCapture = async () => {
    setStatusMsg("Alt-Tab to Path of Exile 2 — capturing in 3 seconds...");
    setCountdown(3);
    for (let i = 3; i > 0; i--) {
      setCountdown(i);
      await new Promise((r) => setTimeout(r, 1000));
    }
    setCountdown(0);
    try {
      const res = await invoke<SnapshotPayload>("capture_snapshot_cmd", {
        delayMs: 0,
        manualInsetPx: insetPx,
      });
      setSnapshot(res);
      setInsetPx(res.grid.recommendedInsetPx);
      setStatusMsg(
        `Captured ${res.grid.referenceWidth}x${res.grid.referenceHeight} & detected ${res.grid.slots.length} skill slots.`,
      );
    } catch (err) {
      setStatusMsg(`Capture error: ${String(err)}`);
    }
  };

  const handleInsetChange = async (nextInset: number) => {
    setInsetPx(nextInset);
    if (!snapshot) return;
    try {
      const grid = await invoke<SnapshotPayload["grid"]>("reanalyze_grid_cmd", {
        manualInsetPx: nextInset,
      });
      setSnapshot((prev) => (prev ? { ...prev, grid } : prev));
    } catch {
      // Ignore if snapshot not cached
    }
  };

  const promoteSlotToAura = async (slot: DetectedSkillSlot) => {
    if (!activeProfile || !snapshot) return;
    const cropId = crypto.randomUUID();
    const placementId = crypto.randomUUID();
    const auraId = crypto.randomUUID();

    const crop: CropRegion = {
      id: cropId,
      label: slot.label,
      x: slot.x,
      y: slot.y,
      width: slot.width,
      height: slot.height,
      shape: "rect",
      insetPx,
      arc: null,
      points: null,
      referenceWidth: snapshot.grid.referenceWidth,
      referenceHeight: snapshot.grid.referenceHeight,
    };

    const placement: OverlayPlacement = {
      id: placementId,
      cropRegionId: cropId,
      x: Math.round(snapshot.grid.referenceWidth * 0.42 + activeProfile.overlayPlacements.length * 72),
      y: Math.round(snapshot.grid.referenceHeight * 0.62),
      width: slot.width,
      height: slot.height,
      scale: 1.25,
      opacity: 1,
      cornerRadius: 6,
      clipShape: "none",
      outlineColor: "#d4af37",
      outlineThickness: 2,
      shadowColor: "#000000",
      shadowSpread: 4,
      arcStraightened: false,
      pointGap: 16,
      rotationDegrees: 0,
      mirrored: false,
      referenceWidth: snapshot.grid.referenceWidth,
      referenceHeight: snapshot.grid.referenceHeight,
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
      showRadialSwipe: true,
      readyGlow: true,
      hideWhenReady: false,
      soundId: "chime",
      soundVolume: 0.7,
      customAsset: null,
    };

    await updateProfile({
      ...activeProfile,
      cropRegions: [...activeProfile.cropRegions, crop],
      overlayPlacements: [...activeProfile.overlayPlacements, placement],
      skillAuras: [...activeProfile.skillAuras, aura],
    });
    setSelectedAuraId(auraId);
    setStatusMsg(`Added "${slot.label}" as a Smart Skill Aura.`);
  };

  const toggleHudLock = async () => {
    if (!boot) return;
    await invoke("set_overlay_locked_cmd", { locked: !boot.config.overlayLocked });
    await refreshBootstrap();
  };

  const toggleHudVisible = async () => {
    if (!boot) return;
    const next = !boot.hudEnabled;
    await invoke("set_hud_visible_cmd", { enabled: next });
    setBoot((prev) => (prev ? { ...prev, hudEnabled: next } : prev));
  };

  const handleOpenCropEditor = async () => {
    await invoke("open_crop_editor_cmd");
  };

  const handleCreateProfile = async () => {
    const name = window.prompt("New character/build profile name:", "New Exile Build");
    if (!name?.trim()) return;
    await invoke("create_profile_cmd", { name: name.trim() });
    await refreshBootstrap();
  };

  const handleDuplicateProfile = async () => {
    if (!activeProfile) return;
    const name = window.prompt("Duplicate profile name:", `${activeProfile.name} Copy`);
    if (!name?.trim()) return;
    await invoke("duplicate_profile_cmd", {
      profileId: activeProfile.id,
      newName: name.trim(),
    });
    await refreshBootstrap();
  };

  const handleDeleteProfile = async () => {
    if (!activeProfile) return;
    if (!window.confirm(`Delete profile "${activeProfile.name}"?`)) return;
    await invoke("delete_profile_cmd", { profileId: activeProfile.id });
    await refreshBootstrap();
  };

  const handleExportProfile = async () => {
    if (!activeProfile) return;
    const json = await invoke<string>("export_profile_json", {
      profileId: activeProfile.id,
    });
    await navigator.clipboard.writeText(json);
    setStatusMsg(`Copied "${activeProfile.name}" JSON to clipboard.`);
  };

  const handleImportProfile = async () => {
    if (!importText.trim()) return;
    try {
      await invoke("import_profile_json", { rawJson: importText.trim() });
      setImportText("");
      await refreshBootstrap();
      setStatusMsg("Imported profile successfully.");
    } catch (err) {
      setStatusMsg(`Import failed: ${String(err)}`);
    }
  };

  if (!boot || !activeProfile) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-amber-300">
        Awakening Wraeclast Reliquary...
      </div>
    );
  }

  const selectedAura =
    activeProfile.skillAuras.find((a) => a.id === selectedAuraId) ??
    activeProfile.skillAuras[0] ??
    null;
  const selectedPlacement = selectedAura
    ? activeProfile.overlayPlacements.find((p) => p.id === selectedAura.placementId) ?? null
    : null;
  const selectedCrop = selectedAura
    ? activeProfile.cropRegions.find((c) => c.id === selectedAura.cropRegionId) ?? null
    : null;

  const updateSelectedAura = async (patch: Partial<SkillAuraConfig>) => {
    if (!selectedAura) return;
    await updateProfile({
      ...activeProfile,
      skillAuras: activeProfile.skillAuras.map((a) =>
        a.id === selectedAura.id ? { ...a, ...patch } : a,
      ),
    });
  };

  const updateSelectedPlacement = async (patch: Partial<OverlayPlacement>) => {
    if (!selectedPlacement) return;
    await updateProfile({
      ...activeProfile,
      overlayPlacements: activeProfile.overlayPlacements.map((p) =>
        p.id === selectedPlacement.id ? { ...p, ...patch } : p,
      ),
    });
  };

  const deleteSelectedAura = async () => {
    if (!selectedAura) return;
    await updateProfile({
      ...activeProfile,
      cropRegions: activeProfile.cropRegions.filter((c) => c.id !== selectedAura.cropRegionId),
      overlayPlacements: activeProfile.overlayPlacements.filter(
        (p) => p.id !== selectedAura.placementId,
      ),
      skillAuras: activeProfile.skillAuras.filter((a) => a.id !== selectedAura.id),
    });
    setSelectedAuraId(null);
  };

  return (
    <div className="flex h-full flex-col bg-[#0c0a09] text-stone-200">
      {/* Header */}
      <header className="flex flex-wrap items-center justify-between gap-3 border-b border-amber-500/25 bg-[#130f0c] px-4 py-3">
        <div className="flex items-center gap-3">
          <div className="flex h-9 w-9 items-center justify-center rounded border border-amber-400/60 bg-gradient-to-br from-amber-500/25 to-stone-950 font-black text-amber-300">
            WA
          </div>
          <div>
            <h1 className="text-sm font-black tracking-widest text-amber-300 uppercase">
              Wraeclast Aura
            </h1>
            <div className="flex items-center gap-2 text-[11px] text-stone-400">
              <span>
                PoE 2:{" "}
                <strong className={boot.poeState.running ? "text-emerald-400" : "text-stone-500"}>
                  {boot.poeState.running ? "Running" : "Waiting"}
                </strong>
              </span>
              <span>•</span>
              <span>
                {boot.screenWidth}×{boot.screenHeight} (H-Scaled)
              </span>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={activeProfile.id}
            onChange={(e) =>
              void updateConfig({ ...boot.config, activeProfileId: e.target.value })
            }
            className="rounded border border-amber-500/40 bg-stone-950 px-2.5 py-1.5 text-xs font-semibold text-amber-200"
          >
            {boot.profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
                {p.characterName ? ` (${p.characterName})` : ""}
              </option>
            ))}
          </select>

          <button
            type="button"
            onClick={toggleHudVisible}
            className="reliquary-btn flex items-center gap-1.5 rounded px-2.5 py-1.5 text-xs"
          >
            {boot.hudEnabled ? <Eye className="h-3.5 w-3.5" /> : <EyeOff className="h-3.5 w-3.5" />}
            {boot.hudEnabled ? "HUD On" : "HUD Off"}
          </button>

          <button
            type="button"
            onClick={toggleHudLock}
            className={`flex items-center gap-1.5 rounded px-2.5 py-1.5 text-xs font-semibold ${
              boot.config.overlayLocked
                ? "reliquary-btn"
                : "border border-amber-400 bg-amber-500/20 text-amber-200"
            }`}
          >
            {boot.config.overlayLocked ? (
              <Lock className="h-3.5 w-3.5" />
            ) : (
              <Unlock className="h-3.5 w-3.5" />
            )}
            {boot.config.overlayLocked ? "Locked (Click-Through)" : "Unlocked (Drag HUD)"}
          </button>

          <button
            type="button"
            onClick={() => void invoke("open_data_folder_cmd")}
            className="reliquary-btn flex items-center gap-1.5 rounded px-2.5 py-1.5 text-xs"
            title={boot.externalAssets.dataDir}
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Data Folder
          </button>
        </div>
      </header>

      {/* Navigation Tabs */}
      <nav className="flex border-b border-amber-500/20 bg-[#16120f] px-4">
        {(
          [
            ["scan", "1. Scan & Inset"],
            ["auras", `2. Skill Auras (${activeProfile.skillAuras.length})`],
            ["buffs", `3. Global Buffs (${boot.buffDb.length})`],
            ["profiles", "4. Profiles & Settings"],
          ] as const
        ).map(([key, label]) => (
          <button
            key={key}
            type="button"
            onClick={() => setTab(key)}
            className={`border-b-2 px-4 py-2.5 text-xs font-bold tracking-wide transition ${
              tab === key
                ? "border-amber-400 text-amber-300"
                : "border-transparent text-stone-400 hover:text-amber-200"
            }`}
          >
            {label}
          </button>
        ))}
      </nav>

      {statusMsg && (
        <div className="border-b border-amber-500/20 bg-amber-950/25 px-4 py-1.5 text-xs text-amber-200">
          {statusMsg}
        </div>
      )}

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto p-4">
        {tab === "scan" && (
          <div className="space-y-4">
            <div className="reliquary-card rounded-lg p-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h2 className="text-base font-bold text-amber-300">
                    Delayed Capture & Auto Skill-Bar Grid Detector
                  </h2>
                  <p className="text-xs text-stone-400">
                    Captures PoE 2 after 3s, locates your skill bar, trims ornate borders with Inset, and lets you click slots to turn them into Smart Auras.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={handleOpenCropEditor}
                    className="reliquary-btn flex items-center gap-1.5 rounded px-3 py-2 text-xs"
                  >
                    <PencilRuler className="h-4 w-4" />
                    Drawing Editor (Rect / Arc / Points)
                  </button>
                  <button
                    type="button"
                    onClick={handleDelayedCapture}
                    disabled={countdown > 0}
                    className="reliquary-btn-primary flex items-center gap-1.5 rounded px-3.5 py-2 text-xs"
                  >
                    <Camera className="h-4 w-4" />
                    {countdown > 0 ? `Capturing in ${countdown}...` : "3s Capture & Detect"}
                  </button>
                </div>
              </div>

              <div className="mt-4 flex flex-wrap items-center gap-4">
                <label className="flex items-center gap-3 text-xs text-stone-300">
                  <span>Border Inset Trim: {insetPx}px</span>
                  <input
                    type="range"
                    min={0}
                    max={14}
                    value={insetPx}
                    onChange={(e) => void handleInsetChange(Number(e.target.value))}
                    className="w-44 accent-amber-500"
                  />
                </label>
              </div>
            </div>

            {snapshot && (
              <div className="reliquary-card rounded-lg p-4">
                <div className="mb-2 text-xs font-bold text-amber-300">
                  Detected Skill Slots — Click any slot to add to "{activeProfile.name}":
                </div>
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
                  {snapshot.grid.slots.map((slot) => (
                    <button
                      key={slot.index}
                      type="button"
                      onClick={() => void promoteSlotToAura(slot)}
                      className="reliquary-btn flex flex-col items-start rounded p-2.5 text-left"
                    >
                      <span className="text-xs font-bold text-amber-200">{slot.label}</span>
                      <span className="text-[11px] text-stone-400">
                        {slot.x},{slot.y} • {slot.width}×{slot.height}
                      </span>
                      <span className="mt-1 text-[10px] text-emerald-400">
                        + Add Aura (Inset {slot.insetPx}px)
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {tab === "auras" && (
          <div className="grid gap-4 lg:grid-cols-12">
            <div className="reliquary-card space-y-2 rounded-lg p-3 lg:col-span-4">
              <div className="flex items-center justify-between">
                <h2 className="text-xs font-bold uppercase tracking-wider text-amber-300">
                  Profile Skill Auras
                </h2>
                <button
                  type="button"
                  onClick={handleOpenCropEditor}
                  className="reliquary-btn flex items-center gap-1 rounded px-2 py-1 text-[11px]"
                >
                  <Plus className="h-3 w-3" /> Draw Crop
                </button>
              </div>
              {activeProfile.skillAuras.length === 0 ? (
                <p className="py-6 text-center text-xs text-stone-400">
                  No auras yet. Use "Scan & Inset" or "Drawing Editor" to add skills.
                </p>
              ) : (
                activeProfile.skillAuras.map((aura) => {
                  const crop = activeProfile.cropRegions.find((c) => c.id === aura.cropRegionId);
                  return (
                    <button
                      key={aura.id}
                      type="button"
                      onClick={() => setSelectedAuraId(aura.id)}
                      className={`flex w-full items-center justify-between rounded border px-3 py-2 text-left text-xs ${
                        selectedAura?.id === aura.id
                          ? "border-amber-400 bg-amber-500/15 text-amber-100"
                          : "border-stone-800 bg-stone-950/70 text-stone-300 hover:border-amber-500/40"
                      }`}
                    >
                      <span className="font-semibold">{crop?.label ?? "Aura"}</span>
                      <span className="text-[10px] uppercase text-stone-400">{aura.mode}</span>
                    </button>
                  );
                })
              )}
            </div>

            <div className="reliquary-card rounded-lg p-4 lg:col-span-8">
              {selectedAura && selectedPlacement && selectedCrop ? (
                <div className="space-y-4">
                  <div className="flex items-center justify-between border-b border-amber-500/20 pb-3">
                    <div>
                      <h3 className="text-base font-bold text-amber-300">
                        {selectedCrop.label}
                      </h3>
                      <p className="text-[11px] text-stone-400">
                        Shape: {selectedCrop.shape} • Inset: {selectedCrop.insetPx}px
                      </p>
                    </div>
                    <div className="flex items-center gap-3">
                      <SkillAuraPreview
                        aura={selectedAura}
                        state={{
                          auraId: selectedAura.id,
                          onCooldown: true,
                          remainingSecs: 3.4,
                          totalSecs: 6.0,
                          progress: 0.43,
                          learnedSecs: selectedAura.learnedCooldownSecs,
                          justBecameReady: false,
                        }}
                        clipShape={selectedPlacement.clipShape}
                        cornerRadius={selectedPlacement.cornerRadius}
                        outlineColor={selectedPlacement.outlineColor}
                        outlineThickness={selectedPlacement.outlineThickness}
                      />
                      <button
                        type="button"
                        onClick={() => void deleteSelectedAura()}
                        className="rounded border border-red-900/60 bg-red-950/40 p-2 text-red-300 hover:bg-red-900/60"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </div>

                  <div className="grid gap-3 sm:grid-cols-2">
                    <label className="text-xs text-stone-300">
                      Tracking Mode
                      <select
                        value={selectedAura.mode}
                        onChange={(e) =>
                          void updateSelectedAura({
                            mode: e.target.value as "auto_learn" | "keybind",
                          })
                        }
                        className="mt-1 block w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1.5 text-xs text-amber-100"
                      >
                        <option value="auto_learn">Auto-Learn Cooldown (Pixel + 16pt Swipe)</option>
                        <option value="keybind">Keybind Fixed Duration</option>
                      </select>
                    </label>

                    <label className="text-xs text-stone-300">
                      CD Text Position
                      <select
                        value={selectedAura.cdTextPosition}
                        onChange={(e) =>
                          void updateSelectedAura({
                            cdTextPosition: e.target.value as "center" | "under" | "none",
                          })
                        }
                        className="mt-1 block w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1.5 text-xs text-amber-100"
                      >
                        <option value="center">Center of Icon</option>
                        <option value="under">Under Icon</option>
                        <option value="none">Hidden</option>
                      </select>
                    </label>

                    <label className="text-xs text-stone-300">
                      Clip Shape
                      <select
                        value={selectedPlacement.clipShape}
                        onChange={(e) =>
                          void updateSelectedPlacement({
                            clipShape: e.target.value as ClipShape,
                          })
                        }
                        className="mt-1 block w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1.5 text-xs text-amber-100"
                      >
                        <option value="none">Rounded Square</option>
                        <option value="circle">Circle</option>
                        <option value="shield">Shield</option>
                        <option value="octagon">Octagon</option>
                      </select>
                    </label>

                    <label className="text-xs text-stone-300">
                      Ready Sound
                      <div className="mt-1 flex gap-1.5">
                        <select
                          value={selectedAura.soundId ?? ""}
                          onChange={(e) =>
                            void updateSelectedAura({ soundId: e.target.value || null })
                          }
                          className="block w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1.5 text-xs text-amber-100"
                        >
                          <option value="">Silent</option>
                          {BUILTIN_SOUNDS.map((s) => (
                            <option key={s.id} value={s.id}>
                              {s.label}
                            </option>
                          ))}
                          {boot.externalAssets.sounds.map((file) => (
                            <option key={file} value={`custom:${file}`}>
                              {file}
                            </option>
                          ))}
                        </select>
                        <button
                          type="button"
                          onClick={() =>
                            void playAuraSound(selectedAura.soundId, selectedAura.soundVolume)
                          }
                          className="reliquary-btn rounded px-2"
                        >
                          <Volume2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </label>
                  </div>

                  <div className="flex flex-wrap gap-4 pt-1 text-xs text-stone-300">
                    <label className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={selectedAura.showRadialSwipe}
                        onChange={(e) =>
                          void updateSelectedAura({ showRadialSwipe: e.target.checked })
                        }
                        className="accent-amber-500"
                      />
                      Radial Swipe
                    </label>
                    <label className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={selectedAura.readyGlow}
                        onChange={(e) =>
                          void updateSelectedAura({ readyGlow: e.target.checked })
                        }
                        className="accent-amber-500"
                      />
                      Ready Glow
                    </label>
                    <label className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={selectedAura.hideWhenReady}
                        onChange={(e) =>
                          void updateSelectedAura({ hideWhenReady: e.target.checked })
                        }
                        className="accent-amber-500"
                      />
                      Hide When Ready
                    </label>
                  </div>
                </div>
              ) : (
                <div className="py-12 text-center text-xs text-stone-400">
                  Select an aura on the left to configure cooldowns, clip shapes, and chimes.
                </div>
              )}
            </div>
          </div>
        )}

        {tab === "buffs" && (
          <BuffDbPanel
            config={boot.config}
            profile={activeProfile}
            buffDb={boot.buffDb}
            externalAssets={boot.externalAssets}
            onUpdateConfig={updateConfig}
            onUpdateProfile={updateProfile}
            onUpdateBuffDb={async (next) => {
              const saved = await invoke<BootstrapState["buffDb"]>("save_buff_db_cmd", {
                rules: next,
              });
              setBoot((prev) => (prev ? { ...prev, buffDb: saved } : prev));
            }}
          />
        )}

        {tab === "profiles" && (
          <div className="grid gap-4 md:grid-cols-2">
            <div className="reliquary-card space-y-3 rounded-lg p-4">
              <h2 className="text-sm font-bold text-amber-300">
                Character & Build Profiles
              </h2>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={handleCreateProfile}
                  className="reliquary-btn-primary flex items-center gap-1.5 rounded px-3 py-1.5 text-xs"
                >
                  <Plus className="h-3.5 w-3.5" /> New
                </button>
                <button
                  type="button"
                  onClick={handleDuplicateProfile}
                  className="reliquary-btn flex items-center gap-1.5 rounded px-3 py-1.5 text-xs"
                >
                  <Copy className="h-3.5 w-3.5" /> Duplicate
                </button>
                <button
                  type="button"
                  onClick={handleExportProfile}
                  className="reliquary-btn flex items-center gap-1.5 rounded px-3 py-1.5 text-xs"
                >
                  <Download className="h-3.5 w-3.5" /> Copy JSON
                </button>
                <button
                  type="button"
                  onClick={handleDeleteProfile}
                  className="rounded border border-red-900/60 bg-red-950/40 px-3 py-1.5 text-xs text-red-300"
                >
                  Delete
                </button>
              </div>

              <label className="block text-xs text-stone-300">
                Bound Character Name (optional)
                <input
                  type="text"
                  value={activeProfile.characterName ?? ""}
                  placeholder="e.g. SparkStormweaver"
                  onChange={(e) =>
                    void updateProfile({
                      ...activeProfile,
                      characterName: e.target.value || null,
                    })
                  }
                  className="mt-1 w-full rounded border border-amber-500/30 bg-stone-950 px-2.5 py-1.5 text-xs text-amber-100"
                />
              </label>

              <div className="space-y-1.5">
                <span className="text-xs text-stone-300">Import Profile JSON</span>
                <textarea
                  rows={4}
                  value={importText}
                  onChange={(e) => setImportText(e.target.value)}
                  placeholder="Paste exported profile JSON here..."
                  className="w-full rounded border border-amber-500/30 bg-stone-950 p-2 text-xs text-amber-100"
                />
                <button
                  type="button"
                  onClick={handleImportProfile}
                  className="reliquary-btn flex items-center gap-1.5 rounded px-3 py-1.5 text-xs"
                >
                  <Upload className="h-3.5 w-3.5" /> Import JSON
                </button>
              </div>
            </div>

            <div className="reliquary-card space-y-3 rounded-lg p-4">
              <h2 className="text-sm font-bold text-amber-300">
                Client.txt & External Data Folder
              </h2>
              <label className="block text-xs text-stone-300">
                PoE 2 Client.txt Path
                <input
                  type="text"
                  value={boot.config.clientTxtPath ?? ""}
                  placeholder="C:\Program Files (x86)\Steam\steamapps\common\Path of Exile 2\logs\Client.txt"
                  onChange={(e) =>
                    void updateConfig({
                      ...boot.config,
                      clientTxtPath: e.target.value || null,
                    })
                  }
                  className="mt-1 w-full rounded border border-amber-500/30 bg-stone-950 px-2.5 py-1.5 text-xs text-amber-100"
                />
              </label>

              <label className="flex items-center gap-2 text-xs text-stone-300">
                <input
                  type="checkbox"
                  checked={boot.config.hideInHideout}
                  onChange={(e) =>
                    void updateConfig({
                      ...boot.config,
                      hideInHideout: e.target.checked,
                    })
                  }
                  className="accent-amber-500"
                />
                Auto-hide HUD in Hideout & Towns
              </label>

              <div className="rounded border border-amber-500/20 bg-stone-950/80 p-3 text-xs">
                <div className="mb-1 flex items-center justify-between">
                  <span className="font-semibold text-amber-200">External Assets</span>
                  <button
                    type="button"
                    onClick={async () => {
                      const ext = await invoke<BootstrapState["externalAssets"]>(
                        "rescan_external_assets_cmd",
                      );
                      setBoot((prev) => (prev ? { ...prev, externalAssets: ext } : prev));
                    }}
                    className="reliquary-btn flex items-center gap-1 rounded px-2 py-1 text-[11px]"
                  >
                    <RefreshCw className="h-3 w-3" /> Rescan
                  </button>
                </div>
                <p className="text-[11px] text-stone-400 break-all">
                  {boot.externalAssets.dataDir}
                </p>
                <div className="mt-2 text-[11px] text-stone-300">
                  Sounds: {boot.externalAssets.sounds.length} • Assets:{" "}
                  {boot.externalAssets.assets.length}
                </div>
              </div>
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
