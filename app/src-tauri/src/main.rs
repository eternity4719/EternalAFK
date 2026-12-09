// 发布版不弹控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod store;
mod webview2;

use std::time::Duration;

use commands::AppState;
use eternal_bot::engine::{Cmd, Engine};
// AppState 的配置锁(界面线程和托盘回调都会读)
use parking_lot::Mutex;
use tauri::{
    AppHandle, Manager, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::MacosLauncher;

/// 开机自启时带这个参数:不弹窗口,只在托盘里挂机
const TRAY_ARG: &str = "--tray";

fn main() {
    // 缺 WebView2 时 Tauri 自己弹一个英文报错框就退出,轮不到中文提示,所以在它之前先查
    if !webview2::available() {
        webview2::prompt_install();
        return;
    }
    let dir = store::data_dir();
    init_logging(&dir);
    let (config, password_lost) = store::load(&dir);
    let engine = Engine::start(config.clone(), dir.clone());
    let state = AppState { engine, config: Mutex::new(config), dir, password_lost, ms_code: Mutex::new(None), ms_wait: Mutex::new(None) };
    let start_hidden = std::env::args().any(|a| a == TRAY_ARG);

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![TRAY_ARG])))
        .manage(state)
        .setup(move |app| {
            build_tray(app.handle())?;
            if !start_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let to_tray = window.app_handle().state::<AppState>().config.lock().close_to_tray;
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    quit(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_views,
            commands::get_config,
            commands::default_account,
            commands::save_config,
            commands::start,
            commands::stop,
            commands::start_all,
            commands::stop_all,
            commands::chat,
            commands::drop_slot,
            commands::menu_click,
            commands::menu_close,
            commands::select_slot,
            commands::get_logs,
            commands::get_map,
            commands::stop_map,
            commands::get_stats,
            commands::reset_stats,
            commands::open_data_dir,
            commands::ms_login_start,
            commands::ms_login_wait,
            commands::ms_login_cancel,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        webview2::report_startup_error(&e.to_string());
    }
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 退出:先让所有号下线、统计落盘,再关程序
fn quit(app: &AppHandle) {
    app.state::<AppState>().engine.send(Cmd::Shutdown);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(900));
        app.exit(0);
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "打开主界面", true, None::<&str>)?;
    let start_all = MenuItem::with_id(app, "start_all", "全部上线", true, None::<&str>)?;
    let stop_all = MenuItem::with_id(app, "stop_all", "全部下线", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &PredefinedMenuItem::separator(app)?, &start_all, &stop_all, &PredefinedMenuItem::separator(app)?, &quit_item])?;
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("缺程序图标"))
        .tooltip("永恒挂机")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "start_all" => app.state::<AppState>().engine.send(Cmd::StartAll),
            "stop_all" => app.state::<AppState>().engine.send(Cmd::StopAll),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// 日志写到数据目录的 log.txt(发布版没有控制台;出问题让玩家把这个文件发过来)。超过 5 MB 就从头写
fn init_logging(dir: &std::path::Path) {
    let path = dir.join("log.txt");
    let too_big = std::fs::metadata(&path).is_ok_and(|m| m.len() > 5 * 1024 * 1024);
    let file = std::fs::OpenOptions::new().create(true).append(!too_big).write(true).truncate(too_big).open(&path);
    // 排查问题时可以用环境变量 AFK_LOG 调级别(写法同 RUST_LOG)
    let filter = tracing_subscriber::EnvFilter::try_from_env("AFK_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,azalea=warn,azalea_client=error,azalea_protocol=info,bevy=warn"));
    match file {
        Ok(file) => {
            let _ = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).with_writer(std::sync::Mutex::new(file)).try_init();
        }
        Err(_) => {
            let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
        }
    }
}
