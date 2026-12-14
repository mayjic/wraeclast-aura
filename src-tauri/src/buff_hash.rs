use crate::capture::{crop_rgba, image_to_png_data_url};
use crate::config::DataPaths;
use image::{imageops::FilterType, RgbaImage};
use serde::{Deserialize, Serialize};
use std::fs;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuffRule {
    pub id: String,
    pub name: String,
    pub category: String, // "debuff" | "buff"
    pub phash_hex: String, // 64-bit hex hash (8x8/16x16 sampled average hash)
    pub max_distance: u32,
    pub sound_id: Option<String>,
    pub glow_color: String,
    pub custom_asset: Option<String>,
    pub learned_image_data_url: Option<String>,
    pub is_seed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveBuffAlert {
    pub buff_id: String,
    pub name: String,
    pub category: String,
    pub glow_color: String,
    pub sound_id: Option<String>,
    pub custom_asset: Option<String>,
    pub slot_index: usize,
    pub distance: u32,
}

/// Computes a 64-bit perceptual hash from an icon by resizing to 16x16 grayscale,
/// pooling 2x2 blocks into 8x8 luminance cells, and thresholding against the mean.
pub fn compute_phash_16x16(img: &RgbaImage) -> u64 {
    let small = image::imageops::resize(img, 16, 16, FilterType::Triangle);
    let mut cells = [0.0_f64; 64];
    let mut sum = 0.0;

    for cy in 0..8 {
        for cx in 0..8 {
            let mut block = 0.0;
            for dy in 0..2 {
                for dx in 0..2 {
                    let px = small.get_pixel((cx * 2 + dx) as u32, (cy * 2 + dy) as u32).0;
                    block += 0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64;
                }
            }
            let val = block / 4.0;
            cells[cy * 8 + cx] = val;
            sum += val;
        }
    }

    let mean = sum / 64.0;
    let mut hash: u64 = 0;
    for (idx, val) in cells.iter().enumerate() {
        if *val >= mean {
            hash |= 1u64 << idx;
        }
    }
    hash
}

pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

pub fn parse_hex_hash(hex: &str) -> u64 {
    u64::from_str_radix(hex.trim(), 16).unwrap_or(0)
}

pub fn format_hex_hash(hash: u64) -> String {
    format!("{hash:016x}")
}

pub fn seeded_buff_rules() -> Vec<BuffRule> {
    vec![
        ("seed-shocked", "Shocked", "debuff", "3c7effff7e3c1800", "#38bdf8"),
        ("seed-ignited", "Ignited", "debuff", "183c7effffff3c18", "#f97316"),
        ("seed-bleeding", "Bleeding", "debuff", "18183c7e7e3c1800", "#ef4444"),
        ("seed-frozen", "Frozen", "debuff", "7effffffffff7e3c", "#67e8f9"),
        ("seed-poisoned", "Poisoned", "debuff", "003c7e7e7e3c1800", "#22c55e"),
        ("seed-arcane-surge", "Arcane Surge", "buff", "183c7e7effff3c18", "#a855f7"),
        ("seed-rage", "Rage", "buff", "7e3c18183c7e7e3c", "#dc2626"),
    ]
    .into_iter()
    .map(|(id, name, cat, hex, color)| BuffRule {
        id: id.to_string(),
        name: name.to_string(),
        category: cat.to_string(),
        phash_hex: hex.to_string(),
        max_distance: 10,
        sound_id: Some("alert".to_string()),
        glow_color: color.to_string(),
        custom_asset: None,
        learned_image_data_url: None,
        is_seed: true,
    })
    .collect()
}

pub fn load_buff_db(paths: &DataPaths) -> Vec<BuffRule> {
    if let Ok(raw) = fs::read_to_string(&paths.buff_db_file) {
        if let Ok(rules) = serde_json::from_str::<Vec<BuffRule>>(&raw) {
            if !rules.is_empty() {
                return rules;
            }
        }
    }
    let seeds = seeded_buff_rules();
    let _ = save_buff_db(paths, &seeds);
    seeds
}

pub fn save_buff_db(paths: &DataPaths, rules: &[BuffRule]) -> Result<(), String> {
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(rules).map_err(|e| e.to_string())?;
    fs::write(&paths.buff_db_file, json).map_err(|e| e.to_string())
}

pub fn learn_buff_from_slot(
    paths: &DataPaths,
    strip_img: &RgbaImage,
    slot_index: usize,
    name: String,
    category: String,
    glow_color: String,
) -> Result<BuffRule, String> {
    let slot_size = strip_img.height().max(16) as i32;
    let gap = ((slot_size as f64) * 0.12).round() as i32;
    let stride = slot_size + gap;
    let sx = (slot_index as i32) * stride;
    let cropped = crop_rgba(strip_img, sx, 0, slot_size, slot_size);
    let hash = compute_phash_16x16(&cropped);

    let id = format!("custom-{}", Uuid::new_v4());
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    let png_path = paths.learned_buffs_dir.join(format!("{id}.png"));
    cropped.save(&png_path).map_err(|e| e.to_string())?;
    let data_url = image_to_png_data_url(&cropped).ok();

    let rule = BuffRule {
        id,
        name,
        category,
        phash_hex: format_hex_hash(hash),
        max_distance: 10,
        sound_id: Some("alert".to_string()),
        glow_color,
        custom_asset: None,
        learned_image_data_url: data_url,
        is_seed: false,
    };

    let mut db = load_buff_db(paths);
    db.push(rule.clone());
    save_buff_db(paths, &db)?;
    Ok(rule)
}

/// Scans the global top-left buff/debuff strip into square slots and matches each active slot
/// against enabled BuffRules.
pub fn scan_buff_strip(
    strip_img: &RgbaImage,
    rules: &[BuffRule],
    disabled_ids: &[String],
) -> Vec<ActiveBuffAlert> {
    let slot_size = strip_img.height() as i32;
    if slot_size < 12 || strip_img.width() < slot_size as u32 {
        return Vec::new();
    }
    let gap = ((slot_size as f64) * 0.12).round() as i32;
    let stride = slot_size + gap;
    let max_slots = ((strip_img.width() as i32) / stride.max(1)).min(16) as usize;

    let mut active = Vec::new();
    for idx in 0..max_slots {
        let sx = (idx as i32) * stride;
        let slot = crop_rgba(strip_img, sx, 0, slot_size, slot_size);

        // Skip empty/transparent/dark background slots
        let avg_luma: f64 = slot
            .pixels()
            .map(|p| 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64)
            .sum::<f64>()
            / (slot.width() * slot.height()).max(1) as f64;
        if avg_luma < 18.0 {
            continue;
        }

        let hash = compute_phash_16x16(&slot);
        let mut best: Option<(&BuffRule, u32)> = None;
        for rule in rules {
            if disabled_ids.iter().any(|d| d == &rule.id) {
                continue;
            }
            let target = parse_hex_hash(&rule.phash_hex);
            let dist = hamming_distance(hash, target);
            if dist <= rule.max_distance && best.map(|(_, bd)| dist < bd).unwrap_or(true) {
                best = Some((rule, dist));
            }
        }

        if let Some((rule, dist)) = best {
            active.push(ActiveBuffAlert {
                buff_id: rule.id.clone(),
                name: rule.name.clone(),
                category: rule.category.clone(),
                glow_color: rule.glow_color.clone(),
                sound_id: rule.sound_id.clone(),
                custom_asset: rule.custom_asset.clone(),
                slot_index: idx,
                distance: dist,
            });
        }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn phash_matches_identical_and_slightly_shifted_icon() {
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([20, 20, 20, 255]));
        for y in 8..24 {
            for x in 8..24 {
                img.put_pixel(x, y, Rgba([240, 180, 40, 255]));
            }
        }
        let h1 = compute_phash_16x16(&img);

        // Slight brightness shift
        let mut img2 = RgbaImage::from_pixel(32, 32, Rgba([25, 25, 25, 255]));
        for y in 8..24 {
            for x in 8..24 {
                img2.put_pixel(x, y, Rgba([210, 160, 45, 255]));
            }
        }
        let h2 = compute_phash_16x16(&img2);
        assert!(hamming_distance(h1, h2) <= 4);
    }
}
