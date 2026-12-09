//! 永恒挂机的命令层:界面上每个操作对应这里一个方法。电脑版、安卓版(Tauri 命令)和网页服务(Docker 版的 HTTP 接口)
//! 都只是把请求转到这里,逻辑只写这一份。状态从引擎的 Shared 里读,操作发 Cmd 给引擎,配置落盘走 store。

pub mod store;

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use eternal_bot::{
    config::{AccountConfig, AppConfig},
    engine::{Cmd, Engine, MenuButton},
    microsoft::{self, DeviceCodeResponse},
    state::{AccountStats, BotView, LogLine, MapView},
};
use parking_lot::Mutex;
use serde::Serialize;
use tokio::task::AbortHandle;

pub use store::{PlainSecrets, Secrets};

pub struct Host {
    pub engine: Engine,
    pub config: Mutex<AppConfig>,
    pub dir: PathBuf,
    secrets: Box<dyn Secrets>,
    /// 程序版本(tauri.conf.json 里那个,发版也按它)
    version: String,
    /// 有解不开的密码
    password_lost: bool,
    /// 配置文件坏了,原文件改名成这个留着
    broken_config: Option<String>,
    /// 微软登录:要到了登录码、还没开始等的那一份
    ms_code: Mutex<Option<DeviceCodeResponse>>,
    /// 微软登录:正在等玩家登录的任务,取消时掐掉
    ms_wait: Mutex<Option<AbortHandle>>,
}

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
    data_dir: String,
    password_lost: bool,
    broken_config: Option<String>,
}

#[derive(Serialize)]
pub struct MsCode {
    code: String,
    url: String,
}

impl Host {
    /// 读配置、起引擎
    pub fn new(dir: PathBuf, version: String, secrets: Box<dyn Secrets>) -> Self {
        let loaded = store::load(&dir, secrets.as_ref());
        let engine = Engine::start(loaded.config.clone(), dir.clone());
        Self {
            engine,
            config: Mutex::new(loaded.config),
            dir,
            secrets,
            version,
            password_lost: loaded.password_lost,
            broken_config: loaded.broken_backup,
            ms_code: Mutex::new(None),
            ms_wait: Mutex::new(None),
        }
    }

    pub fn info(&self) -> AppInfo {
        AppInfo {
            version: self.version.clone(),
            data_dir: self.dir.display().to_string(),
            password_lost: self.password_lost,
            broken_config: self.broken_config.clone(),
        }
    }

    /// 所有号的实时状态(界面每 0.7 秒拉一次),按配置里的顺序给
    pub fn views(&self) -> Vec<BotView> {
        let config = self.config.lock();
        let views = self.engine.shared.views.read();
        config
            .accounts
            .iter()
            .map(|a| {
                views.get(&a.name.to_lowercase()).cloned().unwrap_or_else(|| BotView {
                    name: a.name.clone(),
                    ..Default::default()
                })
            })
            .collect()
    }

    pub fn config(&self) -> AppConfig {
        self.config.lock().clone()
    }

    /// 新号的默认设置(界面加号、「恢复默认」都从这里取,默认值只在内核写一份)
    pub fn default_account() -> AccountConfig {
        AccountConfig::default()
    }

    /// 存整份配置,引擎当场生效
    pub fn save_config(&self, config: AppConfig) -> Result<(), String> {
        store::validate(&config)?;
        store::save(&self.dir, &config, self.secrets.as_ref())?;
        *self.config.lock() = config.clone();
        self.engine.send(Cmd::SetConfig(config));
        Ok(())
    }

    pub fn start(&self, name: String) {
        self.engine.send(Cmd::Start(name));
    }

    pub fn stop(&self, name: String) {
        self.engine.send(Cmd::Stop(name));
    }

    pub fn start_all(&self) {
        self.engine.send(Cmd::StartAll);
    }

    pub fn stop_all(&self) {
        self.engine.send(Cmd::StopAll);
    }

    /// 代发聊天或指令(/ 开头)
    pub fn chat(&self, name: String, text: String) -> Result<(), String> {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Ok(());
        }
        if text.chars().count() > 256 {
            return Err("一条消息最多 256 个字".into());
        }
        self.engine.send(Cmd::Chat(name, text));
        Ok(())
    }

    /// 点服务器打开的界面里的一格。button: left / right / shift
    pub fn menu_click(&self, name: String, window: i32, slot: u16, button: &str) -> Result<(), String> {
        let button = match button {
            "left" => MenuButton::Left,
            "right" => MenuButton::Right,
            "shift" => MenuButton::Shift,
            other => return Err(format!("不认识的点法:{other}")),
        };
        self.engine.send(Cmd::MenuClick(name, window, slot, button));
        Ok(())
    }

    /// 关掉服务器打开的界面
    pub fn menu_close(&self, name: String) {
        self.engine.send(Cmd::MenuClose(name));
    }

    /// 丢掉背包某一格(整组)
    pub fn drop_slot(&self, name: String, slot: usize) {
        if slot < 46 {
            self.engine.send(Cmd::Drop(name, slot));
        }
    }

    /// 选快捷栏某一格
    pub fn select_slot(&self, name: String, slot: u8) {
        self.engine.send(Cmd::Select(name, slot));
    }

    /// 转视角(原版角度:水平 0 朝南、90 朝西,俯仰正数低头)
    pub fn look(&self, name: String, yaw: f32, pitch: f32) -> Result<(), String> {
        if !yaw.is_finite() || !pitch.is_finite() {
            return Err("角度不对".into());
        }
        // 水平角规整到 -180~180,和游戏里 F3 显示的一样
        let yaw = (yaw + 180.0).rem_euclid(360.0) - 180.0;
        self.engine.send(Cmd::Look(name, yaw, pitch.clamp(-90.0, 90.0)));
        Ok(())
    }

    pub fn logs(&self, name: &str, after: u64) -> Vec<LogLine> {
        self.engine.shared.logs.lock().since(name, after)
    }

    /// 拉某个号的地形图,顺便告诉引擎只给这个号画
    pub fn map(&self, name: String) -> Option<MapView> {
        let map = self.engine.shared.maps.read().get(&name.to_lowercase()).cloned();
        *self.engine.shared.map_target.write() = Some(name);
        map
    }

    pub fn stop_map(&self) {
        *self.engine.shared.map_target.write() = None;
    }

    pub fn stats(&self) -> BTreeMap<String, AccountStats> {
        self.engine.shared.stats.lock().clone()
    }

    pub fn reset_stats(&self, name: &str) {
        self.engine.shared.stats.lock().remove(&name.to_lowercase());
    }

    /// 微软登录第一步:要登录码。界面显示码、打开登录页,然后调 ms_login_wait
    pub async fn ms_login_start(&self) -> Result<MsCode, String> {
        let res = microsoft::link_code().await?;
        let code = MsCode {
            url: format!("{}?otc={}", res.verification_uri, res.user_code),
            code: res.user_code.clone(),
        };
        *self.ms_code.lock() = Some(res);
        Ok(code)
    }

    /// 微软登录第二步:等玩家在浏览器里登完,返回游戏名
    pub async fn ms_login_wait(&self) -> Result<String, String> {
        let code = self.ms_code.lock().take().ok_or("先要登录码")?;
        let dir = self.dir.clone();
        let task = tokio::spawn(async move { microsoft::finish(code, &dir).await });
        if let Some(old) = self.ms_wait.lock().replace(task.abort_handle()) {
            old.abort();
        }
        task.await.map_err(|_| "已取消".to_owned())?
    }

    /// 关掉登录窗口:不等了
    pub fn ms_login_cancel(&self) {
        self.ms_code.lock().take();
        if let Some(task) = self.ms_wait.lock().take() {
            task.abort();
        }
    }

    /// 退出前:所有号下线、统计落盘(最多等 timeout)
    pub fn shutdown(&self, timeout: Duration) {
        self.engine.shutdown(timeout);
    }
}
