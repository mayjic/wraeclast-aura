use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedRect {
    /// X position relative to viewport width (0.0..1.0)
    pub x_ratio: f64,
    /// Y position relative to viewport height (0.0..1.0)
    pub y_ratio: f64,
    /// Width relative to viewport height (H-scaled)
    pub width_h_ratio: f64,
    /// Height relative to viewport height (H-scaled)
    pub height_h_ratio: f64,
}

impl Default for NormalizedRect {
    fn default() -> Self {
        // Default PoE 2 top-left buff/debuff strip scaled by viewport height
        Self {
            x_ratio: 0.01,
            y_ratio: 0.015,
            width_h_ratio: 0.55,
            height_h_ratio: 0.065,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub active_profile_id: Option<String>,
    pub overlay_locked: bool,
    pub client_txt_path: Option<String>,
    pub hide_in_hideout: bool,
    pub profile_switch_hotkey: String,
    pub global_buff_strip: NormalizedRect,
    pub data_dir_override: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_profile_id: None,
            overlay_locked: true,
            client_txt_path: None,
            hide_in_hideout: true,
            profile_switch_hotkey: "Alt+Shift+P".to_string(),
            global_buff_strip: NormalizedRect::default(),
            data_dir_override: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropRegionArc {
    pub start_x: i32,
    pub start_y: i32,
    pub end_x: i32,
    pub end_y: i32,
    pub control_x: i32,
    pub control_y: i32,
    pub thickness: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropRegionPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropRegion {
    pub id: String,
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub shape: String, // "rect" | "arc" | "points"
    #[serde(default)]
    pub inset_px: i32,
    pub arc: Option<CropRegionArc>,
    pub points: Option<Vec<CropRegionPoint>>,
    pub reference_width: i32,
    pub reference_height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPlacement {
    pub id: String,
    pub crop_region_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
    pub opacity: f64,
    pub corner_radius: i32,
    pub clip_shape: String, // "none" | "circle" | "shield" | "octagon"
    pub outline_color: String,
    pub outline_thickness: i32,
    pub shadow_color: String,
    pub shadow_spread: i32,
    pub arc_straightened: bool,
    pub point_gap: i32,
    pub rotation_degrees: i32,
    pub mirrored: bool,
    pub reference_width: i32,
    pub reference_height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillAuraConfig {
    pub id: String,
    pub crop_region_id: String,
    pub placement_id: String,
    pub mode: String, // "auto_learn" | "keybind"
    pub learned_cooldown_secs: Option<f64>,
    pub manual_duration_secs: f64,
    pub keybind: Option<String>,
    pub cd_text_position: String, // "center" | "under" | "none"
    pub show_radial_swipe: bool,
    pub ready_glow: bool,
    pub hide_when_ready: bool,
    pub sound_id: Option<String>,
    pub sound_volume: f64,
    pub custom_asset: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub character_name: Option<String>,
    pub target_fps: u32,
    pub reference_width: i32,
    pub reference_height: i32,
    pub crop_regions: Vec<CropRegion>,
    pub overlay_placements: Vec<OverlayPlacement>,
    pub skill_auras: Vec<SkillAuraConfig>,
    pub disabled_buff_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Profile {
    pub fn new(name: impl Into<String>, ref_w: i32, ref_h: i32) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            character_name: None,
            target_fps: 30,
            reference_width: ref_w.max(1),
            reference_height: ref_h.max(1),
            crop_regions: Vec::new(),
            overlay_placements: Vec::new(),
            skill_auras: Vec::new(),
            disabled_buff_ids: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalAssets {
    pub data_dir: String,
    pub sounds: Vec<String>,
    pub assets: Vec<String>,
}

pub struct DataPaths {
    pub root: PathBuf,
    pub config_file: PathBuf,
    pub profiles_dir: PathBuf,
    pub buffs_dir: PathBuf,
    pub learned_buffs_dir: PathBuf,
    pub buff_db_file: PathBuf,
    pub sounds_dir: PathBuf,
    pub assets_dir: PathBuf,
}

impl DataPaths {
    pub fn resolve(override_dir: Option<&str>) -> Self {
        let root = if let Some(dir) = override_dir.filter(|s| !s.trim().is_empty()) {
            PathBuf::from(dir)
        } else if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if parent.join("portable.flag").exists() {
                    parent.join("data")
                } else {
                    default_appdata_dir()
                }
            } else {
                default_appdata_dir()
            }
        } else {
            default_appdata_dir()
        };

        let profiles_dir = root.join("profiles");
        let buffs_dir = root.join("buffs");
        let learned_buffs_dir = buffs_dir.join("learned");
        let sounds_dir = root.join("sounds");
        let assets_dir = root.join("assets");

        Self {
            config_file: root.join("config.json"),
            buff_db_file: buffs_dir.join("buff_db.json"),
            root,
            profiles_dir,
            buffs_dir,
            learned_buffs_dir,
            sounds_dir,
            assets_dir,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            &self.root,
            &self.profiles_dir,
            &self.buffs_dir,
            &self.learned_buffs_dir,
            &self.sounds_dir,
            &self.assets_dir,
        ] {
            fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

fn default_appdata_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("WraeclastAura")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".wraeclast-aura")
    } else {
        PathBuf::from("data")
    }
}

pub fn load_config(paths: &DataPaths) -> AppConfig {
    if let Ok(raw) = fs::read_to_string(&paths.config_file) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    let _ = save_config(paths, &cfg);
    cfg
}

pub fn save_config(paths: &DataPaths, cfg: &AppConfig) -> Result<(), String> {
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&paths.config_file, json).map_err(|e| e.to_string())
}

pub fn list_profiles(paths: &DataPaths) -> Vec<Profile> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&paths.profiles_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(profile) = serde_json::from_str::<Profile>(&raw) {
                        out.push(profile);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn save_profile(paths: &DataPaths, profile: &mut Profile) -> Result<(), String> {
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    profile.updated_at = Utc::now().to_rfc3339();
    let safe_id: String = profile
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let filename = if safe_id.is_empty() {
        "default.json".to_string()
    } else {
        format!("{safe_id}.json")
    };
    let json = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
    fs::write(paths.profiles_dir.join(filename), json).map_err(|e| e.to_string())
}

pub fn delete_profile(paths: &DataPaths, profile_id: &str) -> Result<(), String> {
    if let Ok(entries) = fs::read_dir(&paths.profiles_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(p) = serde_json::from_str::<Profile>(&raw) {
                        if p.id == profile_id {
                            fs::remove_file(path).map_err(|e| e.to_string())?;
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn scan_external_assets(paths: &DataPaths) -> ExternalAssets {
    let sounds = list_matching_files(&paths.sounds_dir, &["wav", "mp3", "ogg"]);
    let assets = list_matching_files(&paths.assets_dir, &["png", "webp", "svg"]);
    ExternalAssets {
        data_dir: paths.root.to_string_lossy().to_string(),
        sounds,
        assets,
    }
}

fn list_matching_files(dir: &Path, exts: &[&str]) -> Vec<String> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    let lower = ext.to_ascii_lowercase();
                    if exts.contains(&lower.as_str()) {
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            files.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    files.sort();
    files
}

pub fn read_media_data_url(dir: &Path, filename: &str) -> Result<String, String> {
    let clean_name = Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid filename".to_string())?;
    let full = dir.join(clean_name);
    let bytes = fs::read(&full).map_err(|e| format!("Failed to read {}: {e}", full.display()))?;
    let ext = full
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "png" => "image/png",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    Ok(format!("data:{mime};base64,{}", BASE64.encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_roundtrip_and_asset_scan() {
        let tmp = std::env::temp_dir().join(format!("wraeclast_test_{}", Uuid::new_v4()));
        let paths = DataPaths::resolve(Some(tmp.to_string_lossy().as_ref()));
        paths.ensure_dirs().unwrap();

        let mut profile = Profile::new("Spark Stormweaver", 1920, 1080);
        profile.character_name = Some("StormweaverOne".into());
        save_profile(&paths, &mut profile).unwrap();

        let loaded = list_profiles(&paths);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Spark Stormweaver");
        assert_eq!(loaded[0].character_name.as_deref(), Some("StormweaverOne"));

        fs::write(paths.sounds_dir.join("divine.wav"), b"RIFF").unwrap();
        fs::write(paths.assets_dir.join("badge.png"), b"PNG").unwrap();
        let ext = scan_external_assets(&paths);
        assert_eq!(ext.sounds, vec!["divine.wav"]);
        assert_eq!(ext.assets, vec!["badge.png"]);

        let _ = fs::remove_dir_all(&tmp);
    }
}
