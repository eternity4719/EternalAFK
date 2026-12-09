//! 网页登录:密码对了发一个随机会话令牌放进 Cookie(HttpOnly,浏览器脚本读不到),之后每个请求都核对它。
//! 令牌只记在内存里,程序重启要重新登录。密码输错每次停 1 秒,挡住暴力猜。

use std::{collections::HashMap, time::Duration};

use axum::http::{HeaderMap, header};
use parking_lot::Mutex;
use rand::Rng;

const COOKIE: &str = "afk_session";
/// 登录保持 30 天
const MAX_AGE_SECS: u64 = 30 * 24 * 3600;

pub struct Auth {
    password: String,
    /// 令牌 → 什么时候过期
    sessions: Mutex<HashMap<String, std::time::Instant>>,
}

impl Auth {
    pub fn new(password: String) -> Self {
        Self {
            password,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// 密码对了返回要设置的 Cookie
    pub async fn login(&self, password: &str) -> Option<String> {
        if !same(password.as_bytes(), self.password.as_bytes()) {
            tokio::time::sleep(Duration::from_secs(1)).await;
            return None;
        }
        let token: String = (0..32).map(|_| format!("{:02x}", rand::rng().random::<u8>())).collect();
        let expires = std::time::Instant::now() + Duration::from_secs(MAX_AGE_SECS);
        let mut sessions = self.sessions.lock();
        sessions.retain(|_, at| *at > std::time::Instant::now());
        sessions.insert(token.clone(), expires);
        Some(format!(
            "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={MAX_AGE_SECS}"
        ))
    }

    /// 退出登录:作废这个令牌,返回清掉 Cookie 的设置
    pub fn logout(&self, headers: &HeaderMap) -> String {
        if let Some(token) = token(headers) {
            self.sessions.lock().remove(&token);
        }
        format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0")
    }

    pub fn check(&self, headers: &HeaderMap) -> bool {
        let Some(token) = token(headers) else { return false };
        self.sessions.lock().get(&token).is_some_and(|at| *at > std::time::Instant::now())
    }
}

fn token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| kv.trim().strip_prefix(&format!("{COOKIE}=")).map(str::to_owned))
}

/// 比较密码不提前退出(按位或),不让人从响应时间猜出前几位对没对
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
