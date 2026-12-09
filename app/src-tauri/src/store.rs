//! 数据放哪、账号密码怎么加密(配置的读写在 eternal-host 的 store,三端共用)。
//!
//! 便携优先:exe 旁边的「永恒挂机数据」文件夹,整个目录拷到别的电脑照样用;
//! exe 放在写不进去的地方(Program Files 之类)就退到 %APPDATA%\EternalAFK。
//! 密码用 Windows 的 DPAPI 加密后落盘,只有这台电脑的这个 Windows 用户解得开;
//! 拷到别的电脑上解不开的,密码当空的,界面会提示重新填。
//! 安卓版放在应用私有目录(别的应用读不到),密码不另外加密。

#[cfg(desktop)]
use std::path::Path;
use std::path::PathBuf;

use eternal_host::Secrets;

#[cfg(desktop)]
const PORTABLE_DIR: &str = "永恒挂机数据";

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
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join(PORTABLE_DIR)))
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

/// 这一端的密码加密:Windows 用 DPAPI,安卓不另外加密(应用私有目录别的应用读不到)
pub fn secrets() -> Box<dyn Secrets> {
    #[cfg(windows)]
    let secrets: Box<dyn Secrets> = Box::new(DpapiSecrets);
    #[cfg(not(windows))]
    let secrets: Box<dyn Secrets> = Box::new(eternal_host::PlainSecrets);
    secrets
}

/// DPAPI:只有这台电脑的这个 Windows 用户解得开,落盘写成 `dpapi:<base64>`
#[cfg(windows)]
struct DpapiSecrets;

#[cfg(windows)]
const ENC_PREFIX: &str = "dpapi:";

#[cfg(windows)]
impl Secrets for DpapiSecrets {
    fn protect(&self, plain: &str) -> String {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        match protect(plain.as_bytes()) {
            Some(enc) => format!("{ENC_PREFIX}{}", STANDARD.encode(enc)),
            None => plain.to_owned(),
        }
    }

    fn unprotect(&self, stored: &str) -> Option<String> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let Some(enc) = stored.strip_prefix(ENC_PREFIX) else {
            return (!eternal_host::store::is_encrypted(stored)).then(|| stored.to_owned());
        };
        STANDARD.decode(enc).ok().and_then(|b| unprotect(&b))
    }
}

#[cfg(windows)]
fn protect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData};
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(
            &input,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .ok()?;
        Some(take_blob(out))
    }
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> Option<String> {
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData};
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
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
