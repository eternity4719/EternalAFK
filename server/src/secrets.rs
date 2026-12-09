//! 网页版的账号密码加密:AES-256-GCM,密钥由启动密码(AFK_PASSWORD)派生。
//! 数据目录被人拿走,没有启动密码也解不开;换了启动密码,原来存的密码解不开,界面会提示重新填。

use aes_gcm::{
    Aes256Gcm, KeyInit,
    aead::{Aead, AeadCore, OsRng},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use eternal_host::{Secrets, store::is_encrypted};
use sha2::{Digest, Sha256};

const PREFIX: &str = "aes:";

pub struct AesSecrets {
    cipher: Aes256Gcm,
}

impl AesSecrets {
    pub fn new(password: &str) -> Self {
        let key = Sha256::digest(format!("eternal-afk:{password}").as_bytes());
        Self {
            cipher: Aes256Gcm::new(&key),
        }
    }
}

impl Secrets for AesSecrets {
    fn protect(&self, plain: &str) -> String {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let Ok(sealed) = self.cipher.encrypt(&nonce, plain.as_bytes()) else {
            return plain.to_owned();
        };
        let mut out = nonce.to_vec();
        out.extend(sealed);
        format!("{PREFIX}{}", STANDARD.encode(out))
    }

    fn unprotect(&self, stored: &str) -> Option<String> {
        let Some(enc) = stored.strip_prefix(PREFIX) else {
            return (!is_encrypted(stored)).then(|| stored.to_owned());
        };
        let bytes = STANDARD.decode(enc).ok()?;
        if bytes.len() < 12 {
            return None;
        }
        let (nonce, sealed) = bytes.split_at(12);
        let plain = self.cipher.decrypt(nonce.into(), sealed).ok()?;
        String::from_utf8(plain).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = AesSecrets::new("hunter2");
        let enc = s.protect("我的密码");
        assert!(enc.starts_with(PREFIX));
        assert_eq!(s.unprotect(&enc).as_deref(), Some("我的密码"));
        // 换了启动密码解不开
        assert_eq!(AesSecrets::new("other").unprotect(&enc), None);
        // 没加密的原样,别的端加密的解不开
        assert_eq!(s.unprotect("plain").as_deref(), Some("plain"));
        assert_eq!(s.unprotect("dpapi:AAAA"), None);
    }
}
