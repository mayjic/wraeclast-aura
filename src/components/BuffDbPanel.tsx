import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Plus, ShieldAlert, Sparkles, Trash2, Volume2 } from "lucide-react";
import type { BuffRule, BuffStripPreview } from "../types/aura";
import type { AppConfig, ExternalAssets, Profile } from "../types/profile";
import { BUILTIN_SOUNDS, playAuraSound } from "./AudioEngine";

interface BuffDbPanelProps {
  config: AppConfig;
  profile: Profile;
  buffDb: BuffRule[];
  externalAssets: ExternalAssets;
  onUpdateConfig: (next: AppConfig) => Promise<void>;
  onUpdateProfile: (next: Profile) => Promise<void>;
  onUpdateBuffDb: (next: BuffRule[]) => Promise<void>;
}

export function BuffDbPanel({
  config,
  profile,
  buffDb,
  externalAssets,
  onUpdateConfig,
  onUpdateProfile,
  onUpdateBuffDb,
}: BuffDbPanelProps) {
  const [stripPreview, setStripPreview] = useState<BuffStripPreview | null>(null);
  const [selectedSlot, setSelectedSlot] = useState<number>(0);
  const [newName, setNewName] = useState("");
  const [newCategory, setNewCategory] = useState<"debuff" | "buff">("buff");
  const [newColor, setNewColor] = useState("#d4af37");
  const [status, setStatus] = useState<string | null>(null);

  const handleCaptureStrip = async () => {
    try {
      setStatus("Capturing top-left buff/debuff strip...");
      const res = await invoke<BuffStripPreview>("capture_buff_strip_cmd");
      setStripPreview(res);
      setSelectedSlot(0);
      setStatus("Select the buff/debuff slot you want to learn.");
    } catch (err) {
      setStatus(`Capture failed: ${String(err)}`);
    }
  };

  const handleLearnBuff = async () => {
    if (!newName.trim()) {
      setStatus("Enter a name for the buff or debuff.");
      return;
    }
    try {
      const rule = await invoke<BuffRule>("learn_custom_buff_cmd", {
        req: {
          slotIndex: selectedSlot,
          name: newName.trim(),
          category: newCategory,
          glowColor: newColor,
        },
      });
      await onUpdateBuffDb([...buffDb, rule]);
      setNewName("");
      setStatus(`Learned "${rule.name}" (16x16 pHash ${rule.phashHex}).`);
    } catch (err) {
      setStatus(`Learn failed: ${String(err)}`);
    }
  };

  const toggleProfileBuff = async (buffId: string) => {
    const disabled = new Set(profile.disabledBuffIds);
    if (disabled.has(buffId)) {
      disabled.delete(buffId);
    } else {
      disabled.add(buffId);
    }
    await onUpdateProfile({
      ...profile,
      disabledBuffIds: Array.from(disabled),
    });
  };

  const updateRule = async (ruleId: string, patch: Partial<BuffRule>) => {
    const next = buffDb.map((r) => (r.id === ruleId ? { ...r, ...patch } : r));
    await onUpdateBuffDb(next);
  };

  const deleteRule = async (ruleId: string) => {
    const next = buffDb.filter((r) => r.id !== ruleId);
    await onUpdateBuffDb(next);
  };

  return (
    <div className="space-y-4">
      <div className="reliquary-card rounded-lg p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-bold tracking-wide text-amber-300">
              Global Top-Left Buff & Debuff Strip
            </h2>
            <p className="text-xs text-stone-400">
              Single global strip scaled by viewport height (H). Icons are matched by 16×16 perceptual hash regardless of slot shifting.
            </p>
          </div>
          <button
            type="button"
            onClick={handleCaptureStrip}
            className="reliquary-btn-primary flex items-center gap-2 rounded px-3 py-1.5 text-xs"
          >
            <Plus className="h-4 w-4" />
            Capture Strip & Learn Custom Buff
          </button>
        </div>

        <div className="mt-3 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <label className="text-xs text-stone-300">
            X Ratio
            <input
              type="number"
              step="0.005"
              value={config.globalBuffStrip.xRatio}
              onChange={(e) =>
                void onUpdateConfig({
                  ...config,
                  globalBuffStrip: {
                    ...config.globalBuffStrip,
                    xRatio: Number(e.target.value) || 0,
                  },
                })
              }
              className="mt-1 w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1 text-xs text-amber-100"
            />
          </label>
          <label className="text-xs text-stone-300">
            Y Ratio
            <input
              type="number"
              step="0.005"
              value={config.globalBuffStrip.yRatio}
              onChange={(e) =>
                void onUpdateConfig({
                  ...config,
                  globalBuffStrip: {
                    ...config.globalBuffStrip,
                    yRatio: Number(e.target.value) || 0,
                  },
                })
              }
              className="mt-1 w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1 text-xs text-amber-100"
            />
          </label>
          <label className="text-xs text-stone-300">
            Width (H-Ratio)
            <input
              type="number"
              step="0.02"
              value={config.globalBuffStrip.widthHRatio}
              onChange={(e) =>
                void onUpdateConfig({
                  ...config,
                  globalBuffStrip: {
                    ...config.globalBuffStrip,
                    widthHRatio: Number(e.target.value) || 0.2,
                  },
                })
              }
              className="mt-1 w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1 text-xs text-amber-100"
            />
          </label>
          <label className="text-xs text-stone-300">
            Slot Height (H-Ratio)
            <input
              type="number"
              step="0.005"
              value={config.globalBuffStrip.heightHRatio}
              onChange={(e) =>
                void onUpdateConfig({
                  ...config,
                  globalBuffStrip: {
                    ...config.globalBuffStrip,
                    heightHRatio: Number(e.target.value) || 0.05,
                  },
                })
              }
              className="mt-1 w-full rounded border border-amber-500/30 bg-stone-950 px-2 py-1 text-xs text-amber-100"
            />
          </label>
        </div>

        {status && <p className="mt-2 text-xs text-amber-300/90">{status}</p>}

        {stripPreview && (
          <div className="mt-3 rounded border border-amber-500/25 bg-stone-950/90 p-3">
            <div className="mb-2 text-xs font-semibold text-stone-300">
              Click a captured slot to train:
            </div>
            <div className="flex flex-wrap gap-2">
              {stripPreview.slots.map((slotUrl, idx) => (
                <button
                  key={idx}
                  type="button"
                  onClick={() => setSelectedSlot(idx)}
                  className={`rounded border p-1 transition ${
                    selectedSlot === idx
                      ? "border-amber-400 ring-2 ring-amber-400/50"
                      : "border-stone-700 hover:border-amber-500/50"
                  }`}
                >
                  <img src={slotUrl} alt={`Slot ${idx + 1}`} className="h-10 w-10 object-contain" />
                </button>
              ))}
            </div>
            <div className="mt-3 flex flex-wrap items-end gap-2">
              <label className="text-xs text-stone-300">
                Buff / Debuff Name
                <input
                  type="text"
                  placeholder="e.g. Arcane Surge"
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  className="mt-1 block w-48 rounded border border-amber-500/30 bg-stone-900 px-2 py-1 text-xs text-amber-100"
                />
              </label>
              <label className="text-xs text-stone-300">
                Category
                <select
                  value={newCategory}
                  onChange={(e) => setNewCategory(e.target.value as "buff" | "debuff")}
                  className="mt-1 block rounded border border-amber-500/30 bg-stone-900 px-2 py-1 text-xs text-amber-100"
                >
                  <option value="buff">Buff</option>
                  <option value="debuff">Debuff / Ailment</option>
                </select>
              </label>
              <label className="text-xs text-stone-300">
                Glow
                <input
                  type="color"
                  value={newColor}
                  onChange={(e) => setNewColor(e.target.value)}
                  className="mt-1 block h-7 w-10 cursor-pointer rounded border border-amber-500/30 bg-stone-900"
                />
              </label>
              <button
                type="button"
                onClick={handleLearnBuff}
                className="reliquary-btn-primary rounded px-3 py-1.5 text-xs"
              >
                Save to Global DB
              </button>
            </div>
          </div>
        )}
      </div>

      <div className="reliquary-card rounded-lg p-4">
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-sm font-bold text-amber-300">
            Perceptual-Hash Library ({buffDb.length} rules — active toggles apply to "{profile.name}")
          </h3>
        </div>
        <div className="grid gap-2 md:grid-cols-2">
          {buffDb.map((rule) => {
            const enabled = !profile.disabledBuffIds.includes(rule.id);
            return (
              <div
                key={rule.id}
                className={`flex items-center justify-between gap-2 rounded border p-2.5 ${
                  enabled
                    ? "border-amber-500/30 bg-stone-950/80"
                    : "border-stone-800 bg-stone-950/40 opacity-60"
                }`}
              >
                <div className="flex items-center gap-2.5">
                  <input
                    type="checkbox"
                    checked={enabled}
                    onChange={() => void toggleProfileBuff(rule.id)}
                    className="h-4 w-4 accent-amber-500"
                  />
                  {rule.learnedImageDataUrl ? (
                    <img
                      src={rule.learnedImageDataUrl}
                      alt={rule.name}
                      className="h-8 w-8 rounded border border-amber-500/40 object-cover"
                    />
                  ) : (
                    <div
                      className="flex h-8 w-8 items-center justify-center rounded border"
                      style={{ borderColor: rule.glowColor, color: rule.glowColor }}
                    >
                      {rule.category === "debuff" ? (
                        <ShieldAlert className="h-4 w-4" />
                      ) : (
                        <Sparkles className="h-4 w-4" />
                      )}
                    </div>
                  )}
                  <div>
                    <div className="text-xs font-bold text-amber-100">{rule.name}</div>
                    <div className="text-[10px] uppercase tracking-wider text-stone-400">
                      {rule.category} • pHash {rule.phashHex.slice(0, 8)}
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-1.5">
                  <select
                    value={rule.soundId ?? ""}
                    onChange={(e) =>
                      void updateRule(rule.id, { soundId: e.target.value || null })
                    }
                    className="rounded border border-amber-500/25 bg-stone-900 px-1.5 py-1 text-[11px] text-amber-100"
                  >
                    <option value="">Silent</option>
                    {BUILTIN_SOUNDS.map((s) => (
                      <option key={s.id} value={s.id}>
                        {s.label}
                      </option>
                    ))}
                    {externalAssets.sounds.map((file) => (
                      <option key={file} value={`custom:${file}`}>
                        {file}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    title="Test Sound"
                    onClick={() => void playAuraSound(rule.soundId, 0.7)}
                    className="reliquary-btn rounded p-1"
                  >
                    <Volume2 className="h-3.5 w-3.5" />
                  </button>
                  {!rule.isSeed && (
                    <button
                      type="button"
                      title="Delete Custom Buff"
                      onClick={() => void deleteRule(rule.id)}
                      className="rounded border border-red-900/60 bg-red-950/40 p-1 text-red-300 hover:bg-red-900/60"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
