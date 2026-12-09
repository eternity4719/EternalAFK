//! 网页界面调的接口:POST /api/<命令名>,请求体是参数(和电脑版 Tauri 命令同名同参数),
//! 成功回 JSON 结果,出错回 400 + 一条中文错误。全部转给 Host,逻辑和电脑版是同一份。

use eternal_host::Host;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

fn arg<T: DeserializeOwned>(args: &Value) -> Result<T, String> {
    serde_json::from_value(args.clone()).map_err(|e| format!("参数不对:{e}"))
}

fn ok<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

#[derive(serde::Deserialize)]
struct Name {
    name: String,
}

#[derive(serde::Deserialize)]
struct NameSlot<T> {
    name: String,
    slot: T,
}

pub async fn dispatch(host: &Host, cmd: &str, args: Value) -> Result<Value, String> {
    match cmd {
        "app_info" => ok(host.info()),
        "get_views" => ok(host.views()),
        "get_config" => ok(host.config()),
        "default_account" => ok(Host::default_account()),
        "save_config" => {
            #[derive(serde::Deserialize)]
            struct A {
                config: eternal_bot::config::AppConfig,
            }
            ok(host.save_config(arg::<A>(&args)?.config)?)
        }
        "start" => ok(host.start(arg::<Name>(&args)?.name)),
        "stop" => ok(host.stop(arg::<Name>(&args)?.name)),
        "start_all" => ok(host.start_all()),
        "stop_all" => ok(host.stop_all()),
        "chat" => {
            #[derive(serde::Deserialize)]
            struct A {
                name: String,
                text: String,
            }
            let a: A = arg(&args)?;
            ok(host.chat(a.name, a.text)?)
        }
        "menu_click" => {
            #[derive(serde::Deserialize)]
            struct A {
                name: String,
                window: i32,
                slot: u16,
                button: String,
            }
            let a: A = arg(&args)?;
            ok(host.menu_click(a.name, a.window, a.slot, &a.button)?)
        }
        "menu_close" => ok(host.menu_close(arg::<Name>(&args)?.name)),
        "drop_slot" => {
            let a: NameSlot<usize> = arg(&args)?;
            ok(host.drop_slot(a.name, a.slot))
        }
        "select_slot" => {
            let a: NameSlot<u8> = arg(&args)?;
            ok(host.select_slot(a.name, a.slot))
        }
        "look" => {
            #[derive(serde::Deserialize)]
            struct A {
                name: String,
                yaw: f32,
                pitch: f32,
            }
            let a: A = arg(&args)?;
            ok(host.look(a.name, a.yaw, a.pitch)?)
        }
        "get_logs" => {
            #[derive(serde::Deserialize)]
            struct A {
                name: String,
                after: u64,
            }
            let a: A = arg(&args)?;
            ok(host.logs(&a.name, a.after))
        }
        "get_map" => ok(host.map(arg::<Name>(&args)?.name)),
        "stop_map" => ok(host.stop_map()),
        "get_stats" => ok(host.stats()),
        "reset_stats" => ok(host.reset_stats(&arg::<Name>(&args)?.name)),
        "ms_login_start" => ok(host.ms_login_start().await?),
        "ms_login_wait" => ok(host.ms_login_wait().await?),
        "ms_login_cancel" => ok(host.ms_login_cancel()),
        _ => Err(format!("网页版没有这个操作:{cmd}")),
    }
}
