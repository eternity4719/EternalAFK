//! 永恒挂机网页版(Docker 版):不带窗口,跑和电脑版同一套挂机内核,浏览器打开就是同一套界面。
//!
//! 环境变量:
//! - `AFK_PASSWORD`(必填,至少 6 位):网页登录密码,也用来加密存下来的账号密码。没设就不启动,
//!   不然谁扫到端口都能操作你的号
//! - `AFK_PORT`:端口,默认 8080
//! - `AFK_DATA`:数据目录(配置、统计、微软登录令牌),默认 ./data,Docker 镜像里是 /data
//! - `AFK_LOG`:日志级别,写法同 RUST_LOG

mod api;
mod auth;
mod secrets;

use std::{net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use eternal_host::Host;
use rust_embed::RustEmbed;
use serde_json::Value;
use tracing::{error, info};

use crate::auth::Auth;

/// 界面:app 目录 npm run build 出来的 dist,编进程序里
#[derive(RustEmbed)]
#[folder = "../app/dist"]
struct Assets;

/// 版本号和电脑版、安卓版一致,都取 tauri.conf.json 的
fn version() -> String {
    let conf: Value = serde_json::from_str(include_str!("../../app/src-tauri/tauri.conf.json")).unwrap_or_default();
    conf["version"].as_str().unwrap_or("0.0.0").to_owned()
}

struct App {
    host: Host,
    auth: Auth,
}

#[tokio::main]
async fn main() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("AFK_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,azalea=warn,azalea_client=error,azalea_protocol=info,bevy=warn"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let password = std::env::var("AFK_PASSWORD").unwrap_or_default();
    if password.chars().count() < 6 {
        error!("没有设置网页登录密码:启动时加上环境变量 AFK_PASSWORD(至少 6 位),比如 docker run -e AFK_PASSWORD=你的密码 ...");
        std::process::exit(1);
    }
    let port: u16 = std::env::var("AFK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let dir = PathBuf::from(std::env::var("AFK_DATA").unwrap_or_else(|_| "data".into()));
    let _ = std::fs::create_dir_all(&dir);

    let version = version();
    info!("永恒挂机网页版 {version},数据目录 {}", dir.display());
    let host = Host::new(dir, version, Box::new(secrets::AesSecrets::new(&password)));
    let app = Arc::new(App {
        host,
        auth: Auth::new(password),
    });

    let router = Router::new()
        .route("/api/session", get(session))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/{cmd}", post(command))
        .fallback(asset)
        .with_state(app.clone());

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            error!("端口 {port} 用不了:{e}");
            std::process::exit(1);
        }
    };
    info!("网页界面:http://<这台机器的地址>:{port}");
    let served = axum::serve(listener, router).with_graceful_shutdown(shutdown_signal()).await;
    if let Err(e) = served {
        error!("网页服务出错:{e}");
    }
    // 停容器(docker stop)时:所有号下线、统计落盘
    info!("正在退出:号下线、统计存盘");
    let _ = tokio::task::spawn_blocking(move || app.host.shutdown(Duration::from_secs(5))).await;
}

/// Ctrl+C 或者 docker stop 发的 SIGTERM
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = term => {}
    }
}

/// 登录没有(界面打开时先问,没登录就显示登录页)
async fn session(State(app): State<Arc<App>>, headers: HeaderMap) -> Json<Value> {
    Json(serde_json::json!({ "logged_in": app.auth.check(&headers) }))
}

async fn login(State(app): State<Arc<App>>, Json(body): Json<Value>) -> Response {
    let password = body["password"].as_str().unwrap_or_default();
    match app.auth.login(password).await {
        Some(cookie) => (StatusCode::OK, [(header::SET_COOKIE, cookie)], Json(Value::Null)).into_response(),
        None => (StatusCode::UNAUTHORIZED, Json(Value::String("密码不对".into()))).into_response(),
    }
}

async fn logout(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let cookie = app.auth.logout(&headers);
    (StatusCode::OK, [(header::SET_COOKIE, cookie)], Json(Value::Null)).into_response()
}

async fn command(State(app): State<Arc<App>>, Path(cmd): Path<String>, headers: HeaderMap, body: Option<Json<Value>>) -> Response {
    if !app.auth.check(&headers) {
        return (StatusCode::UNAUTHORIZED, Json(Value::String("没登录".into()))).into_response();
    }
    let args = body.map(|Json(v)| v).unwrap_or(Value::Null);
    match api::dispatch(&app.host, &cmd, args).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(Value::String(e))).into_response(),
    }
}

/// 界面的静态文件;找不到的路径都给 index.html(登录页、各页面都是它)
async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let (path, file) = match Assets::get(path).filter(|_| !path.is_empty()) {
        Some(f) => (path, f),
        None => match Assets::get("index.html") {
            Some(f) => ("index.html", f),
            None => return (StatusCode::NOT_FOUND, "界面没编进程序:先在 app 目录 npm run build 再编译").into_response(),
        },
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    // 带哈希的打包文件永久缓存;index.html 每次都要新的(换版本后能拿到新文件名)
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [
            (header::CONTENT_TYPE, mime.as_ref().to_owned()),
            (header::CACHE_CONTROL, cache.to_owned()),
        ],
        file.data,
    )
        .into_response()
}
