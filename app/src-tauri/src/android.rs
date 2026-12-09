//! 只有安卓版才有的:界面没了进程照样活着接着挂、重新打开时补窗口、退出。
//!
//! 安卓上从最近任务里划掉,界面(Activity)被销毁,Tauri 看到一个窗口都没了就请求退出,
//! 不拦的话进程直接结束,前台服务也保不住。拦下来以后进程由前台服务撑着,号接着挂;
//! 再点图标系统新建一个界面,Tauri 发 ActivityRequested,这时按配置补一个主窗口挂上去,不然是白屏。

use std::{sync::OnceLock, time::Duration};

use tauri::{AppHandle, Manager, RunEvent, WebviewWindowBuilder};
use tracing::{info, warn};

use eternal_host::Host;

/// 给通知栏「退出」用(从 Java 那边进来,拿不到别的上下文)
static APP: OnceLock<AppHandle> = OnceLock::new();

pub fn setup(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

pub fn on_event(app: &AppHandle, event: RunEvent) {
    match event {
        // code 为 None 是系统/用户操作引起的(界面全没了),拦住;自己调 exit 带了退出码,放行
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::ActivityRequested { activity_id, .. } => {
            info!("界面重新打开,补主窗口");
            let Some(config) = app.config().app.windows.first().cloned() else {
                return;
            };
            let window = WebviewWindowBuilder::from_config(app, &config).and_then(|b| b.activity_id(activity_id).build());
            if let Err(e) = window {
                warn!("补主窗口失败:{e}");
            }
        }
        _ => {}
    }
}

/// 退出:所有号下线、统计落盘,再结束进程(常驻通知随进程一起没)
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        app.state::<Host>().shutdown(Duration::from_secs(5));
        app.exit(0);
        // 界面已经没了的时候事件循环不一定还转得动,兜底
        std::thread::sleep(Duration::from_secs(2));
        std::process::exit(0);
    });
}

/// 几个号在挂(在线、在连、等着重连都算)。保活服务定时问一下:没有号在挂就放掉唤醒锁,不白白耗电
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_mcyyy_eternal_1afk_AfkService_nativeActiveCount(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
) -> i32 {
    let Some(app) = APP.get() else { return 0 };
    let Some(state) = app.try_state::<Host>() else { return 0 };
    state
        .engine
        .shared
        .views
        .read()
        .values()
        .filter(|v| v.status != eternal_bot::state::Status::Offline)
        .count() as i32
}

/// 通知栏上点「退出」(AfkService.nativeQuit)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_mcyyy_eternal_1afk_AfkService_nativeQuit(_env: *mut std::ffi::c_void, _class: *mut std::ffi::c_void) {
    match APP.get() {
        Some(app) => quit(app),
        None => std::process::exit(0),
    }
}
