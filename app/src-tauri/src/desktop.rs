//! 只有电脑版才有的:托盘、开机自启、只开一个程序、关窗口缩到托盘。

use std::time::Duration;

use eternal_bot::engine::Cmd;
use tauri::{
    App, AppHandle, Builder, Manager, Window, WindowEvent, Wry,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::MacosLauncher;

use eternal_host::Host;

/// 开机自启时带这个参数:不弹窗口,只在托盘里挂机
const TRAY_ARG: &str = "--tray";

pub fn plugins(builder: Builder<Wry>) -> Builder<Wry> {
    builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![TRAY_ARG])))
}

pub fn setup(app: &App) -> tauri::Result<()> {
    build_tray(app.handle())?;
    if !std::env::args().any(|a| a == TRAY_ARG) {
        show_main(app.handle());
    }
    Ok(())
}

/// 关窗口:按设置缩到托盘接着挂,或者真退出
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else { return };
    api.prevent_close();
    if window.app_handle().state::<Host>().config.lock().close_to_tray {
        let _ = window.hide();
    } else {
        quit(window.app_handle());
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
    app.state::<Host>().engine.send(Cmd::Shutdown(None));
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
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &PredefinedMenuItem::separator(app)?,
            &start_all,
            &stop_all,
            &PredefinedMenuItem::separator(app)?,
            &quit_item,
        ],
    )?;
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("缺程序图标"))
        .tooltip("永恒挂机")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "start_all" => app.state::<Host>().engine.send(Cmd::StartAll),
            "stop_all" => app.state::<Host>().engine.send(Cmd::StopAll),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}
