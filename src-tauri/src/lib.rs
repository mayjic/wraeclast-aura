mod buff_hash;
mod capture;
mod client_log;
mod config;
mod cooldown;
mod grid_detect;
mod poe_window;

use buff_hash::{
    load_buff_db, save_buff_db, scan_buff_strip, ActiveBuffAlert, BuffRule,
};
use capture::{
    capture_fullscreen, capture_region, crop_rgba, image_to_png_data_url, primary_screen_size,
};
use client_log::{ClientLogState, ClientLogWatcher};
use config::{
    delete_profile, list_profiles, load_config, read_media_data_url, save_config, save_profile,
    scan_external_assets, AppConfig, DataPaths, ExternalAssets, Profile,
};
use cooldown::{CooldownEngine, CooldownState};
use grid_detect::{detect_skill_bar_grid, GridDetectionResult};
use image::RgbaImage;
use poe_window::{apply_overlay_window_flags, query_poe_window_state, PoeWindowState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub config: AppConfig,
    pub profiles: Vec<Profile>,
    pub buff_db: Vec<BuffRule>,
    pub cooldown_engine: CooldownEngine,
    pub client_log_watcher: ClientLogWatcher,
    pub last_snapshot: Option<RgbaImage>,
    pub last_buff_strip: Option<RgbaImage>,
    pub hud_enabled: bool,
}

type SharedState = Arc<Mutex<AppState>>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub config: AppConfig,
    pub profiles: Vec<Profile>,
    pub buff_db: Vec<BuffRule>,
    pub external_assets: ExternalAssets,
    pub poe_state: PoeWindowState,
    pub client_log: ClientLogState,
    pub screen_width: i32,
    pub screen_height: i32,
    pub hud_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPayload {
    pub image_data_url: String,
    pub grid: GridDetectionResult,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuffStripPreview {
    pub strip_data_url: String,
    pub slots: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudTickPayload {
    pub should_show: bool,
    pub locked: bool,
    pub poe_state: PoeWindowState,
    pub client_log: ClientLogState,
    pub skill_states: Vec<CooldownState>,
    pub crop_frames: HashMap<String, String>,
    pub active_buffs: Vec<ActiveBuffAlert>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnBuffRequest {
    pub slot_index: usize,
    pub name: String,
    pub category: String,
    pub glow_color: String,
}

fn data_paths_from_config(cfg: &AppConfig) -> DataPaths {
    DataPaths::resolve(cfg.data_dir_override.as_deref())
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, SharedState>) -> BootstrapState {
    let guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    let (sw, sh) = primary_screen_size();
    BootstrapState {
        config: guard.config.clone(),
        profiles: guard.profiles.clone(),
        buff_db: guard.buff_db.clone(),
        external_assets: scan_external_assets(&paths),
        poe_state: query_poe_window_state(),
        client_log: guard.client_log_watcher.state.clone(),
        screen_width: sw,
        screen_height: sh,
        hud_enabled: guard.hud_enabled,
    }
}

#[tauri::command]
fn save_app_config(
    app: AppHandle,
    state: State<'_, SharedState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&config);
    save_config(&paths, &config)?;
    guard.config = config.clone();
    sync_hud_window_flags(&app, guard.config.overlay_locked);
    let _ = app.emit("state-updated", ());
    Ok(config)
}

#[tauri::command]
fn create_profile_cmd(state: State<'_, SharedState>, name: String) -> Result<Profile, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    let (sw, sh) = primary_screen_size();
    let mut profile = Profile::new(name, sw, sh);
    save_profile(&paths, &mut profile)?;
    guard.profiles.push(profile.clone());
    guard.config.active_profile_id = Some(profile.id.clone());
    save_config(&paths, &guard.config)?;
    Ok(profile)
}

#[tauri::command]
fn duplicate_profile_cmd(
    state: State<'_, SharedState>,
    profile_id: String,
    new_name: String,
) -> Result<Profile, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    let source = guard
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .cloned()
        .ok_or_else(|| "Source profile not found".to_string())?;
    let mut cloned = source;
    cloned.id = uuid::Uuid::new_v4().to_string();
    cloned.name = new_name;
    save_profile(&paths, &mut cloned)?;
    guard.profiles.push(cloned.clone());
    guard.config.active_profile_id = Some(cloned.id.clone());
    save_config(&paths, &guard.config)?;
    Ok(cloned)
}

#[tauri::command]
fn save_profile_cmd(
    app: AppHandle,
    state: State<'_, SharedState>,
    mut profile: Profile,
) -> Result<Profile, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    save_profile(&paths, &mut profile)?;
    if let Some(existing) = guard.profiles.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile.clone();
    } else {
        guard.profiles.push(profile.clone());
    }
    let _ = app.emit("state-updated", ());
    Ok(profile)
}

#[tauri::command]
fn delete_profile_cmd(state: State<'_, SharedState>, profile_id: String) -> Result<Vec<Profile>, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    delete_profile(&paths, &profile_id)?;
    guard.profiles.retain(|p| p.id != profile_id);
    if guard.profiles.is_empty() {
        let (sw, sh) = primary_screen_size();
        let mut fallback = Profile::new("Default Exile", sw, sh);
        save_profile(&paths, &mut fallback)?;
        guard.profiles.push(fallback);
    }
    if guard.config.active_profile_id.as_deref() == Some(profile_id.as_str()) {
        guard.config.active_profile_id = guard.profiles.first().map(|p| p.id.clone());
        save_config(&paths, &guard.config)?;
    }
    Ok(guard.profiles.clone())
}

#[tauri::command]
fn export_profile_json(state: State<'_, SharedState>, profile_id: String) -> Result<String, String> {
    let guard = state.lock().unwrap();
    let profile = guard
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| "Profile not found".to_string())?;
    serde_json::to_string_pretty(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn import_profile_json(state: State<'_, SharedState>, raw_json: String) -> Result<Profile, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    let mut profile = serde_json::from_str::<Profile>(&raw_json).map_err(|e| e.to_string())?;
    profile.id = uuid::Uuid::new_v4().to_string();
    save_profile(&paths, &mut profile)?;
    guard.profiles.push(profile.clone());
    guard.config.active_profile_id = Some(profile.id.clone());
    save_config(&paths, &guard.config)?;
    Ok(profile)
}

#[tauri::command]
fn capture_snapshot_cmd(
    state: State<'_, SharedState>,
    delay_ms: u64,
    manual_inset_px: Option<i32>,
) -> Result<SnapshotPayload, String> {
    if delay_ms > 0 {
        std::thread::sleep(Duration::from_millis(delay_ms.min(10_000)));
    }
    let img = capture_fullscreen()?;
    let data_url = image_to_png_data_url(&img)?;
    let grid = detect_skill_bar_grid(&img, manual_inset_px);

    let mut guard = state.lock().unwrap();
    guard.last_snapshot = Some(img);

    Ok(SnapshotPayload {
        image_data_url: data_url,
        grid,
    })
}

#[tauri::command]
fn get_last_snapshot_cmd(
    state: State<'_, SharedState>,
    manual_inset_px: Option<i32>,
) -> Result<Option<SnapshotPayload>, String> {
    let guard = state.lock().unwrap();
    let Some(ref img) = guard.last_snapshot else {
        return Ok(None);
    };
    let data_url = image_to_png_data_url(img)?;
    let grid = detect_skill_bar_grid(img, manual_inset_px);
    Ok(Some(SnapshotPayload {
        image_data_url: data_url,
        grid,
    }))
}

#[tauri::command]
fn reanalyze_grid_cmd(
    state: State<'_, SharedState>,
    manual_inset_px: Option<i32>,
) -> Result<GridDetectionResult, String> {
    let guard = state.lock().unwrap();
    let img = guard
        .last_snapshot
        .as_ref()
        .ok_or_else(|| "Capture a fullscreen snapshot first".to_string())?;
    Ok(detect_skill_bar_grid(img, manual_inset_px))
}

#[tauri::command]
fn capture_buff_strip_cmd(state: State<'_, SharedState>) -> Result<BuffStripPreview, String> {
    let (sw, sh) = primary_screen_size();
    let strip_cfg = {
        let guard = state.lock().unwrap();
        guard.config.global_buff_strip.clone()
    };
    let x = (strip_cfg.x_ratio * sw as f64).round() as i32;
    let y = (strip_cfg.y_ratio * sh as f64).round() as i32;
    let w = (strip_cfg.width_h_ratio * sh as f64).round().max(32.0) as i32;
    let h = (strip_cfg.height_h_ratio * sh as f64).round().max(16.0) as i32;

    let strip = capture_region(x, y, w, h)?;
    let strip_data_url = image_to_png_data_url(&strip)?;

    let slot_size = strip.height().max(16) as i32;
    let gap = ((slot_size as f64) * 0.12).round() as i32;
    let stride = (slot_size + gap).max(1);
    let count = ((strip.width() as i32) / stride).min(12).max(1) as usize;
    let mut slots = Vec::with_capacity(count);
    for idx in 0..count {
        let crop = crop_rgba(&strip, (idx as i32) * stride, 0, slot_size, slot_size);
        slots.push(image_to_png_data_url(&crop)?);
    }

    let mut guard = state.lock().unwrap();
    guard.last_buff_strip = Some(strip);
    Ok(BuffStripPreview {
        strip_data_url,
        slots,
    })
}

#[tauri::command]
fn learn_custom_buff_cmd(
    state: State<'_, SharedState>,
    req: LearnBuffRequest,
) -> Result<BuffRule, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    let strip = guard
        .last_buff_strip
        .as_ref()
        .ok_or_else(|| "Capture the global buff strip first".to_string())?;
    let rule = buff_hash::learn_buff_from_slot(
        &paths,
        strip,
        req.slot_index,
        req.name,
        req.category,
        req.glow_color,
    )?;
    guard.buff_db.push(rule.clone());
    Ok(rule)
}

#[tauri::command]
fn save_buff_db_cmd(state: State<'_, SharedState>, rules: Vec<BuffRule>) -> Result<Vec<BuffRule>, String> {
    let mut guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    save_buff_db(&paths, &rules)?;
    guard.buff_db = rules.clone();
    Ok(rules)
}

#[tauri::command]
fn rescan_external_assets_cmd(state: State<'_, SharedState>) -> ExternalAssets {
    let guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    scan_external_assets(&paths)
}

#[tauri::command]
fn get_media_data_url_cmd(
    state: State<'_, SharedState>,
    kind: String,
    filename: String,
) -> Result<String, String> {
    let guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    let dir = match kind.as_str() {
        "sound" => &paths.sounds_dir,
        "asset" => &paths.assets_dir,
        _ => return Err("Invalid media kind".into()),
    };
    read_media_data_url(dir, &filename)
}

#[tauri::command]
fn open_data_folder_cmd(state: State<'_, SharedState>) -> Result<(), String> {
    let guard = state.lock().unwrap();
    let paths = data_paths_from_config(&guard.config);
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&paths.root)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn set_overlay_locked_cmd(app: AppHandle, state: State<'_, SharedState>, locked: bool) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    guard.config.overlay_locked = locked;
    let paths = data_paths_from_config(&guard.config);
    save_config(&paths, &guard.config)?;
    sync_hud_window_flags(&app, locked);
    if !locked {
        if let Some(hud) = app.get_webview_window("hud") {
            let _ = hud.show();
        }
        guard.hud_enabled = true;
    }
    let _ = app.emit("state-updated", ());
    Ok(())
}

#[tauri::command]
fn set_hud_visible_cmd(app: AppHandle, state: State<'_, SharedState>, enabled: bool) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    guard.hud_enabled = enabled;
    if let Some(hud) = app.get_webview_window("hud") {
        if enabled {
            let _ = hud.show();
            sync_hud_window_flags(&app, guard.config.overlay_locked);
        } else {
            let _ = hud.hide();
        }
    }
    Ok(())
}

#[tauri::command]
fn open_crop_editor_cmd(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("crop") {
        let _ = win.show();
        let _ = win.set_focus();
        #[cfg(windows)]
        if let Ok(hwnd) = win.hwnd() {
            apply_overlay_window_flags(hwnd.0 as isize, false);
        }
    }
    Ok(())
}

#[tauri::command]
fn close_crop_editor_cmd(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("crop") {
        let _ = win.hide();
    }
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.set_focus();
    }
    Ok(())
}

#[tauri::command]
fn trigger_aura_keybind_cmd(state: State<'_, SharedState>, aura_id: String) {
    let mut guard = state.lock().unwrap();
    guard.cooldown_engine.trigger_keybind(&aura_id);
}

fn sync_hud_window_flags(app: &AppHandle, locked: bool) {
    if let Some(hud) = app.get_webview_window("hud") {
        #[cfg(windows)]
        if let Ok(hwnd) = hud.hwnd() {
            apply_overlay_window_flags(hwnd.0 as isize, locked);
        }
        let _ = locked;
    }
}

fn spawn_capture_loop(app: AppHandle, shared: SharedState) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(45));

        let (hud_enabled, locked, hide_in_hideout, client_path, strip_cfg, active_profile, buff_db) = {
            let mut guard = shared.lock().unwrap();
            let client_txt_path = guard.config.client_txt_path.clone();
            let client_log = guard.client_log_watcher.poll(client_txt_path.as_deref());
            let _ = client_log;
            let active_id = guard.config.active_profile_id.clone();
            let profile = active_id
                .as_deref()
                .and_then(|id| guard.profiles.iter().find(|p| p.id == id).cloned())
                .or_else(|| guard.profiles.first().cloned());

            (
                guard.hud_enabled,
                guard.config.overlay_locked,
                guard.config.hide_in_hideout,
                guard.client_log_watcher.state.clone(),
                guard.config.global_buff_strip.clone(),
                profile,
                guard.buff_db.clone(),
            )
        };

        if !hud_enabled {
            continue;
        }

        let poe_state = query_poe_window_state();
        let should_show = !locked
            || (poe_state.running
                && poe_state.focused
                && !(hide_in_hideout && client_path.in_hideout_or_town));

        if !should_show {
            let _ = app.emit(
                "hud-tick",
                HudTickPayload {
                    should_show: false,
                    locked,
                    poe_state,
                    client_log: client_path,
                    skill_states: Vec::new(),
                    crop_frames: HashMap::new(),
                    active_buffs: Vec::new(),
                },
            );
            continue;
        }

        let (sw, sh) = primary_screen_size();
        let mut skill_states = Vec::new();
        let mut crop_frames = HashMap::new();
        let mut active_buffs = Vec::new();

        if let Some(ref profile) = active_profile {
            if let Ok(full) = capture_fullscreen() {
                let mut guard = shared.lock().unwrap();
                for crop in &profile.crop_regions {
                    let ref_h = crop.reference_height.max(1) as f64;
                    let scale = sh as f64 / ref_h;
                    let inset = crop.inset_px.max(0);
                    let rx = ((crop.x + inset) as f64 * scale).round() as i32;
                    let ry = ((crop.y + inset) as f64 * scale).round() as i32;
                    let rw = ((crop.width - inset * 2).max(8) as f64 * scale).round() as i32;
                    let rh = ((crop.height - inset * 2).max(8) as f64 * scale).round() as i32;
                    let sub = crop_rgba(&full, rx, ry, rw, rh);

                    if let Some(aura) = profile
                        .skill_auras
                        .iter()
                        .find(|a| a.crop_region_id == crop.id)
                    {
                        let st = guard.cooldown_engine.update_skill(
                            &aura.id,
                            &sub,
                            &aura.mode,
                            aura.learned_cooldown_secs,
                            aura.manual_duration_secs,
                        );
                        skill_states.push(st);
                    }

                    if let Ok(url) = image_to_png_data_url(&sub) {
                        crop_frames.insert(crop.id.clone(), url);
                    }
                }

                // Scan global top-left buff strip
                let bx = (strip_cfg.x_ratio * sw as f64).round() as i32;
                let by = (strip_cfg.y_ratio * sh as f64).round() as i32;
                let bw = (strip_cfg.width_h_ratio * sh as f64).round().max(32.0) as i32;
                let bh = (strip_cfg.height_h_ratio * sh as f64).round().max(16.0) as i32;
                let strip = crop_rgba(&full, bx, by, bw, bh);
                active_buffs = scan_buff_strip(&strip, &buff_db, &profile.disabled_buff_ids);
            }
        }

        let _ = app.emit(
            "hud-tick",
            HudTickPayload {
                should_show: true,
                locked,
                poe_state,
                client_log: client_path,
                skill_states,
                crop_frames,
                active_buffs,
            },
        );
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_cfg = load_config(&DataPaths::resolve(None));
    let paths = data_paths_from_config(&initial_cfg);
    let _ = paths.ensure_dirs();
    let mut profiles = list_profiles(&paths);
    if profiles.is_empty() {
        let (sw, sh) = primary_screen_size();
        let mut p = Profile::new("Default Exile", sw, sh);
        let _ = save_profile(&paths, &mut p);
        profiles.push(p);
    }
    let mut cfg = initial_cfg;
    if cfg.active_profile_id.is_none() {
        cfg.active_profile_id = profiles.first().map(|p| p.id.clone());
        let _ = save_config(&paths, &cfg);
    }
    let buff_db = load_buff_db(&paths);

    let shared = Arc::new(Mutex::new(AppState {
        config: cfg,
        profiles,
        buff_db,
        cooldown_engine: CooldownEngine::new(),
        client_log_watcher: ClientLogWatcher::new(),
        last_snapshot: None,
        last_buff_strip: None,
        hud_enabled: false,
    }));

    let shared_clone = Arc::clone(&shared);

    tauri::Builder::default()
        .manage(shared)
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Some(hud) = app.get_webview_window("hud") {
                #[cfg(windows)]
                if let Ok(hwnd) = hud.hwnd() {
                    apply_overlay_window_flags(hwnd.0 as isize, true);
                }
            }
            spawn_capture_loop(handle, shared_clone);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            save_app_config,
            create_profile_cmd,
            duplicate_profile_cmd,
            save_profile_cmd,
            delete_profile_cmd,
            export_profile_json,
            import_profile_json,
            capture_snapshot_cmd,
            get_last_snapshot_cmd,
            reanalyze_grid_cmd,
            capture_buff_strip_cmd,
            learn_custom_buff_cmd,
            save_buff_db_cmd,
            rescan_external_assets_cmd,
            get_media_data_url_cmd,
            open_data_folder_cmd,
            set_overlay_locked_cmd,
            set_hud_visible_cmd,
            open_crop_editor_cmd,
            close_crop_editor_cmd,
            trigger_aura_keybind_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Wraeclast Aura");
}
