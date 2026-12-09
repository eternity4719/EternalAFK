//! 配置怎么存:数据目录里的 config.json。账号的登录密码落盘前交给 [`Secrets`] 加密,
//! 各端加密方式不一样(电脑版 DPAPI、Docker 版用启动密码派生的密钥、安卓版不另外加密),由外壳传进来。

use std::path::Path;

use eternal_bot::config::AppConfig;

const CONFIG_FILE: &str = "config.json";

/// 账号登录密码的加解密。加密后的字符串自己带前缀(`dpapi:`、`aes:`),认得出是谁加的
pub trait Secrets: Send + Sync {
    /// 落盘前加密;这一端不加密就原样返回
    fn protect(&self, plain: &str) -> String;
    /// 读出来解密。没有任何加密前缀的原样返回(手填的、不加密的端写的);
    /// 是别的加密方式写的、或者密钥不对解不开,返回 None(界面会提示重新填)
    fn unprotect(&self, stored: &str) -> Option<String>;
}

/// 不加密(安卓版:数据在应用私有目录里,别的应用读不到)
pub struct PlainSecrets;

impl Secrets for PlainSecrets {
    fn protect(&self, plain: &str) -> String {
        plain.to_owned()
    }

    fn unprotect(&self, stored: &str) -> Option<String> {
        (!is_encrypted(stored)).then(|| stored.to_owned())
    }
}

/// 是不是哪一端加密过的(前缀是小写字母加冒号,比如 dpapi:、aes:)
pub fn is_encrypted(stored: &str) -> bool {
    ["dpapi:", "aes:"].iter().any(|p| stored.starts_with(p))
}

/// 读出来的配置
pub struct Loaded {
    pub config: AppConfig,
    /// 有解不开的密码(配置是从别的电脑拷过来的、Docker 换了启动密码)
    pub password_lost: bool,
    /// 配置文件坏了(手改打错、旧版程序读新版配置):原文件改名留着的文件名,界面上提示
    pub broken_backup: Option<String>,
}

/// 读配置;没有就给默认配置。坏了也给默认配置,但先把原文件改名留着,不然下一次保存就把原来的号全覆盖了
pub fn load(dir: &Path, secrets: &dyn Secrets) -> Loaded {
    let mut loaded = Loaded {
        config: AppConfig::default(),
        password_lost: false,
        broken_backup: None,
    };
    let path = dir.join(CONFIG_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return loaded;
    };
    let mut cfg = match serde_json::from_str::<AppConfig>(&text) {
        Ok(cfg) => cfg,
        Err(e) => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup = format!("{CONFIG_FILE}.bad-{secs}");
            tracing::warn!("配置文件读不了({e}),改名成 {backup} 留着,先用默认配置");
            loaded.broken_backup = std::fs::rename(&path, dir.join(&backup)).ok().map(|_| backup);
            return loaded;
        }
    };
    for account in &mut cfg.accounts {
        match secrets.unprotect(&account.password) {
            Some(plain) => account.password = plain,
            None => {
                account.password.clear();
                loaded.password_lost = true;
            }
        }
    }
    loaded.config = cfg;
    loaded
}

pub fn save(dir: &Path, cfg: &AppConfig, secrets: &dyn Secrets) -> Result<(), String> {
    let mut stored = cfg.clone();
    for account in stored.accounts.iter_mut().filter(|a| !a.password.is_empty()) {
        account.password = secrets.protect(&account.password);
    }
    let json = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("config.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("写配置失败:{e}"))?;
    std::fs::rename(&tmp, dir.join(CONFIG_FILE)).map_err(|e| format!("写配置失败:{e}"))
}

/// 存之前检查:账号名是合法的游戏名、不重复
pub fn validate(cfg: &AppConfig) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for account in &cfg.accounts {
        let name = account.name.trim();
        if name.is_empty() {
            return Err("账号名不能为空".into());
        }
        if name != account.name {
            return Err(format!("账号名「{name}」前后不能有空格"));
        }
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.len() > 16 {
            return Err(format!("「{name}」不是有效的游戏名:只能用英文字母、数字、下划线,最多 16 个字"));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(format!("账号「{name}」重复了"));
        }
    }
    Ok(())
}
