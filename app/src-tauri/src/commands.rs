//! 前端能调的命令:逐个转给 eternal-host 的 Host(网页服务那边也是转给它,逻辑只有一份)。
//! 只有电脑版、安卓版才有的(开机自启、打开数据文件夹、安卓的退出)写在这里。

use std::collections::BTreeMap;

use eternal_bot::{
    config::{AccountConfig, AppConfig},
    state::{AccountStats, BotView, LogLine, MapView},
};
use eternal_host::{AppInfo, Host, MsCode};
use tauri::{AppHandle, State};

#[tauri::command]
pub fn app_info(host: State<'_, Host>) -> AppInfo {
    host.info()
}

#[tauri::command]
pub fn get_views(host: State<'_, Host>) -> Vec<BotView> {
    host.views()
}

#[tauri::command]
pub fn get_config(host: State<'_, Host>) -> AppConfig {
    host.config()
}

#[tauri::command]
pub fn default_account() -> AccountConfig {
    Host::default_account()
}

#[tauri::command]
pub fn save_config(app: AppHandle, host: State<'_, Host>, config: AppConfig) -> Result<(), String> {
    #[cfg(desktop)]
    let autostart_changed = host.config.lock().launch_at_login != config.launch_at_login;
    #[cfg(desktop)]
    let launch_at_login = config.launch_at_login;
    host.save_config(config)?;
    // 开机自启只在开关真的变了时去改注册表,不是每次保存都写
    #[cfg(desktop)]
    if autostart_changed {
        use tauri_plugin_autostart::ManagerExt;
        let autostart = app.autolaunch();
        let _ = if launch_at_login { autostart.enable() } else { autostart.disable() };
    }
    #[cfg(mobile)]
    let _ = app;
    Ok(())
}

#[tauri::command]
pub fn start(host: State<'_, Host>, name: String) {
    host.start(name);
}

#[tauri::command]
pub fn stop(host: State<'_, Host>, name: String) {
    host.stop(name);
}

#[tauri::command]
pub fn start_all(host: State<'_, Host>) {
    host.start_all();
}

#[tauri::command]
pub fn stop_all(host: State<'_, Host>) {
    host.stop_all();
}

#[tauri::command]
pub fn chat(host: State<'_, Host>, name: String, text: String) -> Result<(), String> {
    host.chat(name, text)
}

#[tauri::command]
pub fn menu_click(host: State<'_, Host>, name: String, window: i32, slot: u16, button: String) -> Result<(), String> {
    host.menu_click(name, window, slot, &button)
}

#[tauri::command]
pub fn menu_close(host: State<'_, Host>, name: String) {
    host.menu_close(name);
}

#[tauri::command]
pub fn drop_slot(host: State<'_, Host>, name: String, slot: usize) {
    host.drop_slot(name, slot);
}

#[tauri::command]
pub fn select_slot(host: State<'_, Host>, name: String, slot: u8) {
    host.select_slot(name, slot);
}

#[tauri::command]
pub fn look(host: State<'_, Host>, name: String, yaw: f32, pitch: f32) -> Result<(), String> {
    host.look(name, yaw, pitch)
}

#[tauri::command]
pub fn get_logs(host: State<'_, Host>, name: String, after: u64) -> Vec<LogLine> {
    host.logs(&name, after)
}

#[tauri::command]
pub fn get_map(host: State<'_, Host>, name: String) -> Option<MapView> {
    host.map(name)
}

#[tauri::command]
pub fn stop_map(host: State<'_, Host>) {
    host.stop_map();
}

#[tauri::command]
pub fn get_stats(host: State<'_, Host>) -> BTreeMap<String, AccountStats> {
    host.stats()
}

#[tauri::command]
pub fn reset_stats(host: State<'_, Host>, name: String) {
    host.reset_stats(&name);
}

#[tauri::command]
pub async fn ms_login_start(host: State<'_, Host>) -> Result<MsCode, String> {
    host.ms_login_start().await
}

#[tauri::command]
pub async fn ms_login_wait(host: State<'_, Host>) -> Result<String, String> {
    host.ms_login_wait().await
}

#[tauri::command]
pub fn ms_login_cancel(host: State<'_, Host>) {
    host.ms_login_cancel();
}

#[tauri::command]
pub fn open_data_dir(host: State<'_, Host>) -> Result<(), String> {
    tauri_plugin_opener::open_path(host.dir.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// 安卓版设置页的「退出」:所有号下线、统计落盘再结束(电脑版退出走托盘菜单)
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    #[cfg(target_os = "android")]
    crate::android::quit(&app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}
