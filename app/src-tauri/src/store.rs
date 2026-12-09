//! 数据放哪、配置怎么存。
//!
//! 便携优先:exe 旁边的「永恒挂机数据」文件夹,整个目录拷到别的电脑照样用;
//! exe 放在写不进去的地方(Program Files 之类)就退到 %APPDATA%\EternalAFK。
//! 密码用 Windows 的 DPAPI 加密后落盘,只有这台电脑的这个 Windows 用户解得开;
//! 拷到别的电脑上解不开的,密码当空的,界面会提示重新填。
//! 安卓版放在应用私有目录(别的应用读不到),密码不另外加密。

use std::path::{Path, PathBuf};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use eternal_bot::config::AppConfig;

#[cfg(desktop)]
const PORTABLE_DIR: &str = "永恒挂机数据";
const CONFIG_FILE: &str = "config.json";
const ENC_PREFIX: &str = "dpapi:";

/// 安卓:应用自己的私有目录(卸载时一起删)
#[cfg(mobile)]
pub fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    use tauri::Manager;
    let dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(desktop)]
pub fn data_dir(_app: &tauri::AppHandle) -> PathBuf {
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.join(PORTABLE_DIR)))
        && writable(&dir)
    {
        return dir;
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("EternalAFK");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(desktop)]
fn writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".probe");
    let ok = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// 读配置;没有或坏了就给默认配置。返回(配置, 有没有解不开的密码)
pub fn load(dir: &Path) -> (AppConfig, bool) {
    let Ok(text) = std::fs::read_to_string(dir.join(CONFIG_FILE)) else {
        return (AppConfig::default(), false);
    };
    let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) else {
        return (AppConfig::default(), false);
    };
    let mut lost = false;
    for account in &mut cfg.accounts {
        if let Some(enc) = account.password.strip_prefix(ENC_PREFIX) {
            match STANDARD.decode(enc).ok().and_then(|b| unprotect(&b)) {
                Some(plain) => account.password = plain,
                None => {
                    account.password.clear();
                    lost = true;
                }
            }
        }
    }
    (cfg, lost)
}

pub fn save(dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    let mut stored = cfg.clone();
    for account in &mut stored.accounts {
        if !account.password.is_empty()
            && let Some(enc) = protect(account.password.as_bytes())
        {
            account.password = format!("{ENC_PREFIX}{}", STANDARD.encode(enc));
        }
    }
    let json = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("config.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("写配置失败:{e}"))?;
    std::fs::rename(&tmp, dir.join(CONFIG_FILE)).map_err(|e| format!("写配置失败:{e}"))
}

#[cfg(windows)]
fn protect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, windows::core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        Some(take_blob(out))
    }
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> Option<String> {
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        String::from_utf8(take_blob(out)).ok()
    }
}

/// 拷出 DPAPI 返回的缓冲区并交还给系统
#[cfg(windows)]
unsafe fn take_blob(blob: windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB) -> Vec<u8> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    let bytes = unsafe { std::slice::from_raw_parts(blob.pbData, blob.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(Some(HLOCAL(blob.pbData as _)));
    }
    bytes
}

// 安卓:数据在应用私有目录里,别的应用读不到,不另外加密
#[cfg(not(windows))]
fn protect(_data: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
fn unprotect(data: &[u8]) -> Option<String> {
    String::from_utf8(data.to_vec()).ok()
}
