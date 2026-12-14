use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CooldownState {
    pub aura_id: String,
    pub on_cooldown: bool,
    pub remaining_secs: f64,
    pub total_secs: f64,
    pub progress: f64, // 0.0 (just cast) -> 1.0 (ready)
    pub learned_secs: Option<f64>,
    pub just_became_ready: bool,
}

#[derive(Debug, Clone)]
struct SkillTracker {
    baseline_luma: f64,
    dimmed_at: Option<Instant>,
    learned_secs: Option<f64>,
    manual_trigger_at: Option<Instant>,
    was_on_cooldown: bool,
}

impl Default for SkillTracker {
    fn default() -> Self {
        Self {
            baseline_luma: 0.0,
            dimmed_at: None,
            learned_secs: None,
            manual_trigger_at: None,
            was_on_cooldown: false,
        }
    }
}

pub struct CooldownEngine {
    trackers: HashMap<String, SkillTracker>,
}

impl CooldownEngine {
    pub fn new() -> Self {
        Self {
            trackers: HashMap::new(),
        }
    }

    pub fn trigger_keybind(&mut self, aura_id: &str) {
        let entry = self.trackers.entry(aura_id.to_string()).or_default();
        entry.manual_trigger_at = Some(Instant::now());
    }

    pub fn update_skill(
        &mut self,
        aura_id: &str,
        crop: &RgbaImage,
        mode: &str,
        saved_learned_secs: Option<f64>,
        manual_duration_secs: f64,
    ) -> CooldownState {
        let tracker = self.trackers.entry(aura_id.to_string()).or_default();
        if tracker.learned_secs.is_none() {
            tracker.learned_secs = saved_learned_secs;
        }

        if mode == "keybind" {
            let total = manual_duration_secs.max(0.1);
            if let Some(started) = tracker.manual_trigger_at {
                let elapsed = started.elapsed().as_secs_f64();
                if elapsed < total {
                    tracker.was_on_cooldown = true;
                    return CooldownState {
                        aura_id: aura_id.to_string(),
                        on_cooldown: true,
                        remaining_secs: (total - elapsed).max(0.0),
                        total_secs: total,
                        progress: (elapsed / total).clamp(0.0, 1.0),
                        learned_secs: tracker.learned_secs,
                        just_became_ready: false,
                    };
                }
                tracker.manual_trigger_at = None;
                let just_ready = tracker.was_on_cooldown;
                tracker.was_on_cooldown = false;
                return CooldownState {
                    aura_id: aura_id.to_string(),
                    on_cooldown: false,
                    remaining_secs: 0.0,
                    total_secs: total,
                    progress: 1.0,
                    learned_secs: tracker.learned_secs,
                    just_became_ready: just_ready,
                };
            }
            return CooldownState {
                aura_id: aura_id.to_string(),
                on_cooldown: false,
                remaining_secs: 0.0,
                total_secs: total,
                progress: 1.0,
                learned_secs: tracker.learned_secs,
                just_became_ready: false,
            };
        }

        // Auto-learn pixel + 16-point radial swipe sync
        let mean_luma = compute_mean_luma(crop);
        if tracker.baseline_luma <= 1.0 {
            tracker.baseline_luma = mean_luma;
        }

        let is_dim = mean_luma < tracker.baseline_luma * 0.72;
        if is_dim {
            if tracker.dimmed_at.is_none() {
                tracker.dimmed_at = Some(Instant::now());
            }
            let elapsed = tracker.dimmed_at.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
            let swipe_progress = estimate_16pt_radial_progress(crop, tracker.baseline_luma);
            let total = tracker.learned_secs.unwrap_or_else(|| {
                if swipe_progress > 0.15 {
                    (elapsed / swipe_progress).clamp(0.5, 120.0)
                } else {
                    manual_duration_secs.max(1.0)
                }
            });
            let progress = if swipe_progress > 0.05 {
                swipe_progress
            } else {
                (elapsed / total).clamp(0.0, 0.99)
            };
            let remaining = (total * (1.0 - progress)).max(0.0);
            tracker.was_on_cooldown = true;

            CooldownState {
                aura_id: aura_id.to_string(),
                on_cooldown: true,
                remaining_secs: remaining,
                total_secs: total,
                progress,
                learned_secs: tracker.learned_secs,
                just_became_ready: false,
            }
        } else {
            // Smoothly update bright baseline when ready
            tracker.baseline_luma = tracker.baseline_luma * 0.9 + mean_luma * 0.1;
            if let Some(started) = tracker.dimmed_at.take() {
                let measured = started.elapsed().as_secs_f64();
                if measured >= 0.35 && measured <= 120.0 {
                    tracker.learned_secs = Some((measured * 10.0).round() / 10.0);
                }
            }
            let just_ready = tracker.was_on_cooldown;
            tracker.was_on_cooldown = false;
            let total = tracker.learned_secs.unwrap_or(manual_duration_secs.max(1.0));
            CooldownState {
                aura_id: aura_id.to_string(),
                on_cooldown: false,
                remaining_secs: 0.0,
                total_secs: total,
                progress: 1.0,
                learned_secs: tracker.learned_secs,
                just_became_ready: just_ready,
            }
        }
    }
}

pub fn compute_mean_luma(img: &RgbaImage) -> f64 {
    let mut sum = 0.0;
    let mut count = 0usize;
    for px in img.pixels() {
        sum += 0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64;
        count += 1;
    }
    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

/// Samples 16 points clockwise from 12 o'clock around a radius = 35% of icon size
/// to detect how much of the radial cooldown swipe has swept back to bright.
pub fn estimate_16pt_radial_progress(img: &RgbaImage, baseline_luma: f64) -> f64 {
    let w = img.width() as f64;
    let h = img.height() as f64;
    if w < 8.0 || h < 8.0 || baseline_luma <= 1.0 {
        return 0.0;
    }
    let cx = w * 0.5;
    let cy = h * 0.5;
    let r = w.min(h) * 0.35;
    let threshold = baseline_luma * 0.78;

    let mut bright_count = 0usize;
    for i in 0..16 {
        let angle = -std::f64::consts::FRAC_PI_2 + (i as f64) * (std::f64::consts::TAU / 16.0);
        let px_x = (cx + r * angle.cos()).round().clamp(0.0, w - 1.0) as u32;
        let px_y = (cy + r * angle.sin()).round().clamp(0.0, h - 1.0) as u32;
        let px = img.get_pixel(px_x, px_y).0;
        let l = 0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64;
        if l >= threshold {
            bright_count += 1;
        }
    }
    bright_count as f64 / 16.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn radial_swipe_progress_detects_half_swept_icon() {
        let mut img = RgbaImage::from_pixel(40, 40, Rgba([40, 40, 40, 255]));
        // Right half (12 o'clock clockwise to 6 o'clock) is bright
        for y in 0..40 {
            for x in 20..40 {
                img.put_pixel(x, y, Rgba([200, 200, 200, 255]));
            }
        }
        let progress = estimate_16pt_radial_progress(&img, 200.0);
        assert!(progress >= 0.4 && progress <= 0.65);
    }

    #[test]
    fn keybind_mode_counts_down() {
        let mut engine = CooldownEngine::new();
        let dummy = RgbaImage::new(16, 16);
        engine.trigger_keybind("a1");
        let st = engine.update_skill("a1", &dummy, "keybind", None, 4.0);
        assert!(st.on_cooldown);
        assert!(st.remaining_secs > 3.0 && st.remaining_secs <= 4.0);
    }
}
