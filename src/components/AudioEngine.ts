import { invoke } from "@tauri-apps/api/core";

export const BUILTIN_SOUNDS = [
  { id: "chime", label: "Reliquary Chime" },
  { id: "bell", label: "Golden Bell" },
  { id: "pulse", label: "Arcane Pulse" },
  { id: "alert", label: "Crimson Alert" },
] as const;

let sharedCtx: AudioContext | null = null;
const customSoundCache = new Map<string, string>();

function getAudioContext(): AudioContext | null {
  if (typeof window === "undefined") return null;
  if (!sharedCtx) {
    const Ctor = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (Ctor) sharedCtx = new Ctor();
  }
  if (sharedCtx && sharedCtx.state === "suspended") {
    void sharedCtx.resume();
  }
  return sharedCtx;
}

export async function playAuraSound(soundId: string | null | undefined, volume = 0.7): Promise<void> {
  if (!soundId) return;
  const vol = Math.max(0, Math.min(1, volume));

  if (soundId.startsWith("custom:")) {
    const filename = soundId.slice("custom:".length);
    try {
      let dataUrl = customSoundCache.get(filename);
      if (!dataUrl) {
        dataUrl = await invoke<string>("get_media_data_url_cmd", {
          kind: "sound",
          filename,
        });
        customSoundCache.set(filename, dataUrl);
      }
      const audio = new Audio(dataUrl);
      audio.volume = vol;
      await audio.play();
    } catch {
      // Ignore autoplay or missing custom sound errors
    }
    return;
  }

  const ctx = getAudioContext();
  if (!ctx) return;
  const now = ctx.currentTime;
  const gain = ctx.createGain();
  gain.gain.setValueAtTime(0.001, now);
  gain.gain.exponentialRampToValueAtTime(Math.max(0.02, vol * 0.35), now + 0.02);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.42);
  gain.connect(ctx.destination);

  const osc = ctx.createOscillator();
  if (soundId === "bell") {
    osc.type = "triangle";
    osc.frequency.setValueAtTime(880, now);
    osc.frequency.exponentialRampToValueAtTime(1320, now + 0.14);
  } else if (soundId === "pulse") {
    osc.type = "sine";
    osc.frequency.setValueAtTime(520, now);
    osc.frequency.exponentialRampToValueAtTime(780, now + 0.18);
  } else if (soundId === "alert") {
    osc.type = "sawtooth";
    osc.frequency.setValueAtTime(420, now);
    osc.frequency.setValueAtTime(620, now + 0.12);
  } else {
    osc.type = "sine";
    osc.frequency.setValueAtTime(660, now);
    osc.frequency.exponentialRampToValueAtTime(990, now + 0.22);
  }
  osc.connect(gain);
  osc.start(now);
  osc.stop(now + 0.44);
}
