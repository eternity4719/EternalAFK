//! 前端能调的命令。只做转发:状态从引擎的 Shared 里读,操作发 Cmd 给引擎,配置落盘走 store。

use std::{collections::BTreeMap, path::PathBuf};

use eternal_bot::{
    config::{AccountConfig, AppConfig},
    engine::{Cmd, Engine, MenuButton},
    microsoft::{self, DeviceCodeResponse},
    state::{AccountStats, BotView, LogLine, MapView},
};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio::task::AbortHandle;

use crate::store;

pub struct AppState {
    pub engine: Engine,
    pub config: Mutex<AppConfig>,
    pub dir: PathBuf,
    /// 配置是从别的电脑拷过来的,密码解不开
    pub password_lost: bool,
    /// 配置文件坏了,原文件改名成这个留着
    pub broken_config: Option<String>,
    /// 微软登录:要到了登录码、还没开始等的那一份
    pub ms_code: Mutex<Option<DeviceCodeResponse>>,
    /// 微软登录:正在等玩家登录的任务,取消时掐掉
    pub ms_wait: Mutex<Option<AbortHandle>>,
}

impl AppState {
    /// 读配置、起引擎
    pub fn new(dir: PathBuf) -> Self {
        let loaded = store::load(&dir);
        let engine = Engine::start(loaded.config.clone(), dir.clone());
        Self {
            engine,
            config: Mutex::new(loaded.config),
            dir,
            password_lost: loaded.password_lost,
            broken_config: loaded.broken_backup,
            ms_code: Mutex::new(None),
            ms_wait: Mutex::new(None),
        }
    }
}

#[derive(Serialize)]
pub struct MsCode {
    code: String,
    url: String,
}

/// 微软登录第一步:要登录码。界面显示码、打开登录页,然后调 ms_login_wait
#[tauri::command]
pub async fn ms_login_start(state: State<'_, AppState>) -> Result<MsCode, String> {
    let res = microsoft::link_code().await?;
    let code = MsCode { url: format!("{}?otc={}", res.verification_uri, res.user_code), code: res.user_code.clone() };
    *state.ms_code.lock() = Some(res);
    Ok(code)
}

/// 微软登录第二步:等玩家在浏览器里登完,返回游戏名
#[tauri::command]
pub async fn ms_login_wait(state: State<'_, AppState>) -> Result<String, String> {
    let code = state.ms_code.lock().take().ok_or("先要登录码")?;
    let dir = state.dir.clone();
    let task = tokio::spawn(async move { microsoft::finish(code, &dir).await });
    if let Some(old) = state.ms_wait.lock().replace(task.abort_handle()) {
        old.abort();
    }
    task.await.map_err(|_| "已取消".to_owned())?
}

/// 关掉登录窗口:不等了
#[tauri::command]
pub fn ms_login_cancel(state: State<'_, AppState>) {
    state.ms_code.lock().take();
    if let Some(task) = state.ms_wait.lock().take() {
        task.abort();
    }
}

#[derive(Serialize)]
pub struct AppInfo {
    /// tauri.conf.json 里的版本号(发版也按它,两边一致;Cargo.toml 的版本不用管)
    version: String,
    data_dir: String,
    password_lost: bool,
    broken_config: Option<String>,
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: State<'_, AppState>) -> AppInfo {
    AppInfo { version: app.package_info().version.to_string(), data_dir: state.dir.display().to_string(), password_lost: state.password_lost, broken_config: state.broken_config.clone() }
}

/// 所有号的实时状态(界面每 0.7 秒拉一次)
#[tauri::command]
pub fn get_views(state: State<'_, AppState>) -> Vec<BotView> {
    let config = state.config.lock();
    let views = state.engine.shared.views.read();
    // 按配置里的顺序给
    config
        .accounts
        .iter()
        .map(|a| views.get(&a.name.to_lowercase()).cloned().unwrap_or_else(|| BotView { name: a.name.clone(), ..Default::default() }))
        .collect()
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.lock().clone()
}

/// 新号的默认设置(界面加号、「恢复默认」都从这里取,默认值只在内核写一份)
#[tauri::command]
pub fn default_account() -> AccountConfig {
    AccountConfig::default()
}

#[tauri::command]
pub fn save_config(app: AppHandle, state: State<'_, AppState>, config: AppConfig) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for account in &config.accounts {
        let name = account.name.trim();
        if name.is_empty() {
            return Err("账号名不能为空".into());
        }
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.len() > 16 {
            return Err(format!("「{name}」不是有效的游戏名:只能用英文字母、数字、下划线,最多 16 个字"));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(format!("账号「{name}」重复了"));
        }
    }
    store::save(&state.dir, &config)?;
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let autostart = app.autolaunch();
        let _ = if config.launch_at_login { autostart.enable() } else { autostart.disable() };
    }
    #[cfg(mobile)]
    let _ = app;
    *state.config.lock() = config.clone();
    state.engine.send(Cmd::SetConfig(config));
    Ok(())
}

#[tauri::command]
pub fn start(state: State<'_, AppState>, name: String) {
    state.engine.send(Cmd::Start(name));
}

#[tauri::command]
pub fn stop(state: State<'_, AppState>, name: String) {
    state.engine.send(Cmd::Stop(name));
}

#[tauri::command]
pub fn start_all(state: State<'_, AppState>) {
    state.engine.send(Cmd::StartAll);
}

#[tauri::command]
pub fn stop_all(state: State<'_, AppState>) {
    state.engine.send(Cmd::StopAll);
}

#[tauri::command]
pub fn chat(state: State<'_, AppState>, name: String, text: String) -> Result<(), String> {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return Ok(());
    }
    if text.chars().count() > 256 {
        return Err("一条消息最多 256 个字".into());
    }
    state.engine.send(Cmd::Chat(name, text));
    Ok(())
}

/// 点服务器打开的界面里的一格。button: left / right / shift
#[tauri::command]
pub fn menu_click(state: State<'_, AppState>, name: String, window: i32, slot: u16, button: String) -> Result<(), String> {
    let button = match button.as_str() {
        "left" => MenuButton::Left,
        "right" => MenuButton::Right,
        "shift" => MenuButton::Shift,
        other => return Err(format!("不认识的点法:{other}")),
    };
    state.engine.send(Cmd::MenuClick(name, window, slot, button));
    Ok(())
}

/// 安卓版设置页的「退出」:所有号下线、统计落盘再结束(电脑版退出走托盘菜单)
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    #[cfg(target_os = "android")]
    crate::android::quit(&app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}

/// 关掉服务器打开的界面
#[tauri::command]
pub fn menu_close(state: State<'_, AppState>, name: String) {
    state.engine.send(Cmd::MenuClose(name));
}

#[tauri::command]
pub fn drop_slot(state: State<'_, AppState>, name: String, slot: usize) {
    if slot < 46 {
        state.engine.send(Cmd::Drop(name, slot));
    }
}

#[tauri::command]
pub fn select_slot(state: State<'_, AppState>, name: String, slot: u8) {
    state.engine.send(Cmd::Select(name, slot));
}

#[tauri::command]
pub fn get_logs(state: State<'_, AppState>, name: String, after: u64) -> Vec<LogLine> {
    state.engine.shared.logs.lock().since(&name, after)
}

/// 拉某个号的地形图,顺便告诉引擎只给这个号画
#[tauri::command]
pub fn get_map(state: State<'_, AppState>, name: String) -> Option<MapView> {
    *state.engine.shared.map_target.write() = Some(name.clone());
    state.engine.shared.maps.read().get(&name.to_lowercase()).cloned()
}

#[tauri::command]
pub fn stop_map(state: State<'_, AppState>) {
    *state.engine.shared.map_target.write() = None;
}

#[tauri::command]
pub fn get_stats(state: State<'_, AppState>) -> BTreeMap<String, AccountStats> {
    state.engine.shared.stats.lock().clone()
}

#[tauri::command]
pub fn reset_stats(state: State<'_, AppState>, name: String) {
    state.engine.shared.stats.lock().remove(&name.to_lowercase());
}

#[tauri::command]
pub fn open_data_dir(state: State<'_, AppState>) -> Result<(), String> {
    tauri_plugin_opener::open_path(state.dir.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}
