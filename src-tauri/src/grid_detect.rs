use image::RgbaImage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedSkillSlot {
    pub index: usize,
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub inset_px: i32,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GridDetectionResult {
    pub reference_width: i32,
    pub reference_height: i32,
    pub recommended_inset_px: i32,
    pub slots: Vec<DetectedSkillSlot>,
}

/// Detects PoE 2 bottom-right skill bar slots using viewport-height (`H`) scaling
/// and edge-energy / border-contrast analysis, then computes an inner inset to
/// strip ornate frame borders cleanly.
pub fn detect_skill_bar_grid(frame: &RgbaImage, manual_inset_override: Option<i32>) -> GridDetectionResult {
    let fw = frame.width() as i32;
    let fh = frame.height() as i32;
    let h_f = fh.max(1) as f64;

    // PoE 2 skill bar sits in the bottom-right region; slot size scales linearly with H.
    let slot_size = ((h_f * 0.048).round() as i32).clamp(24, 140);
    let recommended_inset = manual_inset_override.unwrap_or_else(|| ((slot_size as f64) * 0.09).round() as i32);

    // Search band in bottom-right quadrant: x in [0.58*W .. 0.99*W], y in [0.82*H .. 0.99*H]
    let search_x0 = ((fw as f64) * 0.58).round() as i32;
    let search_x1 = (fw - slot_size).max(search_x0 + 1);
    let search_y0 = ((fh as f64) * 0.80).round() as i32;
    let search_y1 = (fh - slot_size).max(search_y0 + 1);

    let mut best_row_y = ((fh as f64) * 0.90).round() as i32;
    let mut best_row_score = -1.0_f64;

    let step_y = (slot_size / 8).max(2);
    let mut y = search_y0;
    while y <= search_y1 {
        let mut row_energy = 0.0;
        let mut count = 0;
        let mut x = search_x0;
        while x < search_x1 {
            row_energy += border_contrast_score(frame, x, y, slot_size);
            count += 1;
            x += (slot_size / 4).max(4);
        }
        let avg = if count > 0 { row_energy / count as f64 } else { 0.0 };
        if avg > best_row_score {
            best_row_score = avg;
            best_row_y = y;
        }
        y += step_y;
    }

    // Build 5 primary skill slots + up to 2 rows if second row has strong contrast,
    // anchored cleanly right-to-left or evenly spaced from detected anchor.
    let gap = ((slot_size as f64) * 0.08).round() as i32;
    let stride = slot_size + gap;

    // Find horizontal peak start for a 5-slot bar
    let mut best_x0 = (fw - stride * 5 - (h_f * 0.025) as i32).max(search_x0);
    let mut best_bar_score = -1.0_f64;
    let mut x = search_x0;
    while x + stride * 4 + slot_size <= fw {
        let mut sum = 0.0;
        for i in 0..5 {
            sum += border_contrast_score(frame, x + i * stride, best_row_y, slot_size);
        }
        if sum > best_bar_score {
            best_bar_score = sum;
            best_x0 = x;
        }
        x += (slot_size / 8).max(2);
    }

    let labels = ["Slot 1 (LMB)", "Slot 2 (MMB)", "Slot 3 (RMB)", "Slot 4 (Q)", "Slot 5 (E)"];
    let mut slots = Vec::with_capacity(5);
    for (i, label) in labels.iter().enumerate() {
        let sx = best_x0 + (i as i32) * stride;
        let conf = (border_contrast_score(frame, sx, best_row_y, slot_size) / 60.0).clamp(0.25, 0.99);
        slots.push(DetectedSkillSlot {
            index: i + 1,
            label: (*label).to_string(),
            x: sx,
            y: best_row_y,
            width: slot_size,
            height: slot_size,
            inset_px: recommended_inset,
            confidence: (conf * 100.0).round() / 100.0,
        });
    }

    GridDetectionResult {
        reference_width: fw,
        reference_height: fh,
        recommended_inset_px: recommended_inset,
        slots,
    }
}

fn border_contrast_score(frame: &RgbaImage, x: i32, y: i32, size: i32) -> f64 {
    let fw = frame.width() as i32;
    let fh = frame.height() as i32;
    if x < 0 || y < 0 || x + size >= fw || y + size >= fh || size < 8 {
        return 0.0;
    }

    let mut edge_sum = 0.0;
    let mut samples = 0;
    let step = (size / 6).max(1);
    let mut offset = 2;
    while offset < size - 2 {
        // Top & bottom border contrast
        let top_out = luma(frame.get_pixel((x + offset) as u32, y as u32).0);
        let top_in = luma(frame.get_pixel((x + offset) as u32, (y + 3) as u32).0);
        let bot_out = luma(frame.get_pixel((x + offset) as u32, (y + size - 1) as u32).0);
        let bot_in = luma(frame.get_pixel((x + offset) as u32, (y + size - 4) as u32).0);
        edge_sum += (top_out - top_in).abs() + (bot_out - bot_in).abs();
        samples += 2;
        offset += step;
    }

    if samples == 0 {
        0.0
    } else {
        edge_sum / samples as f64
    }
}

fn luma(px: [u8; 4]) -> f64 {
    0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn detects_5_synthetic_skill_slots_with_inset() {
        let w = 1920u32;
        let h = 1080u32;
        let mut img = RgbaImage::from_pixel(w, h, Rgba([10, 10, 10, 255]));
        let slot = 52i32;
        let stride = 56i32;
        let y0 = 972i32;
        let x0 = 1580i32;
        for i in 0..5 {
            let sx = x0 + i * stride;
            for dx in 0..slot {
                img.put_pixel((sx + dx) as u32, y0 as u32, Rgba([220, 190, 90, 255]));
                img.put_pixel((sx + dx) as u32, (y0 + slot - 1) as u32, Rgba([220, 190, 90, 255]));
            }
        }
        let res = detect_skill_bar_grid(&img, None);
        assert_eq!(res.slots.len(), 5);
        assert!(res.recommended_inset_px >= 4);
        assert!((res.slots[0].y - y0).abs() <= 8);
    }
}
