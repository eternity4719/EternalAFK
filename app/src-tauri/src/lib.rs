//! 永恒挂机的界面外壳:电脑版和安卓版共用这一份,只有电脑版的东西(托盘、开机自启)在 desktop.rs,
//! 只有安卓版的(界面划掉进程不退、补窗口、退出)在 android.rs。

#[cfg(target_os = "android")]
mod android;
mod commands;
#[cfg(desktop)]
mod desktop;
mod store;
#[cfg(desktop)]
mod webview2;

use eternal_host::Host;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 缺 WebView2 时 Tauri 自己弹一个英文报错框就退出,轮不到中文提示,所以在它之前先查
    #[cfg(desktop)]
    if !webview2::available() {
        webview2::prompt_install();
        return;
    }
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(desktop)]
    let builder = desktop::plugins(builder).on_window_event(desktop::on_window_event);
    let app = builder
        .setup(|app| {
            let dir = store::data_dir(app.handle());
            init_logging(&dir);
            let version = app.package_info().version.to_string();
            app.manage(Host::new(dir, version, store::secrets()));
            #[cfg(desktop)]
            desktop::setup(app)?;
            #[cfg(target_os = "android")]
            android::setup(app.handle());
            Ok(())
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
            commands::look,
            commands::get_logs,
            commands::get_map,
            commands::stop_map,
            commands::get_stats,
            commands::reset_stats,
            commands::open_data_dir,
            commands::ms_login_start,
            commands::ms_login_wait,
            commands::ms_login_cancel,
            commands::quit_app,
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|_app, _event| {
            #[cfg(target_os = "android")]
            android::on_event(_app, _event);
        }),
        Err(e) => {
            #[cfg(desktop)]
            webview2::report_startup_error(&e.to_string());
            #[cfg(mobile)]
            tracing::error!("启动失败:{e}");
        }
    }
}

/// 日志写到数据目录的 log.txt(发布版没有控制台;出问题让玩家把这个文件发过来)。超过 5 MB 就从头写
fn init_logging(dir: &std::path::Path) {
    let path = dir.join("log.txt");
    let too_big = std::fs::metadata(&path).is_ok_and(|m| m.len() > 5 * 1024 * 1024);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(!too_big)
        .write(true)
        .truncate(too_big)
        .open(&path);
    // 排查问题时可以用环境变量 AFK_LOG 调级别(写法同 RUST_LOG)
    let filter = tracing_subscriber::EnvFilter::try_from_env("AFK_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,azalea=warn,azalea_client=error,azalea_protocol=info,bevy=warn"));
    match file {
        Ok(file) => {
            let _ = tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_ansi(false)
                .with_writer(std::sync::Mutex::new(file))
                .try_init();
        }
        Err(_) => {
            let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
        }
    }
}
