//! 微软正版登录:和官方启动器的「用代码登录」一样,界面给一串登录码,玩家在浏览器里登微软账号输进去。
//!
//! 登好的令牌存在数据文件夹的 microsoft.json 里(azalea 的缓存格式,按游戏名小写存),
//! 之后上线直接用,过期了 azalea 自己拿刷新令牌续。刷新令牌也失效了(很久没用、改了密码)就要重新登录。

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub use azalea::auth::DeviceCodeResponse;
use azalea::{
    account::{Account, microsoft::MicrosoftAccountOpts},
    auth::{
        self,
        cache::{CachedAccount, get_account_in_cache, set_account_in_cache},
    },
};

const CACHE_FILE: &str = "microsoft.json";

pub fn cache_file(dir: &Path) -> PathBuf {
    dir.join(CACHE_FILE)
}

/// 第一步:向微软要一个登录码。返回的 `user_code` 给玩家看,`verification_uri` 是登录页
pub async fn link_code() -> Result<DeviceCodeResponse, String> {
    auth::get_ms_link_code(&reqwest::Client::new(), None, None)
        .await
        .map_err(|e| format!("连不上微软登录服务器:{e}"))
}

/// 第二步:等玩家在浏览器里登完(最多等登录码的有效期,一般 15 分钟),换成游戏令牌存起来。返回游戏名
pub async fn finish(code: DeviceCodeResponse, dir: &Path) -> Result<String, String> {
    let client = reqwest::Client::new();
    let msa = auth::get_ms_auth_token(&client, code, None).await.map_err(|e| match e {
        auth::GetMicrosoftAuthTokenError::Timeout => "登录码过期了,重新点一次登录".to_owned(),
        e => format!("连不上微软登录服务器:{e}"),
    })?;
    let mc = auth::get_minecraft_token(&client, &msa.data.access_token)
        .await
        .map_err(|e| format!("用这个微软账号登录 Minecraft 失败:{e}"))?;
    let profile = auth::get_profile(&client, &mc.minecraft_access_token)
        .await
        .map_err(|_| "这个微软账号没有 Minecraft:没买正版,或者还没在官方启动器里起过游戏名".to_owned())?;
    let key = profile.name.to_lowercase();
    let name = profile.name.clone();
    set_account_in_cache(
        &cache_file(dir),
        &key,
        CachedAccount {
            cache_key: key.clone(),
            msa,
            xbl: mc.xbl,
            mca: mc.mca,
            profile,
        },
    )
    .await
    .map_err(|e| format!("登录成功了,但保存失败:{e}"))?;
    Ok(name)
}

/// 上线用的账号。令牌过期会联网续一下;续不上 azalea 会转去等人重新登录(要在界面上操作),这里等一会儿就放弃
pub async fn account(name: &str, dir: &Path) -> Result<Account, String> {
    let key = name.to_lowercase();
    let file = cache_file(dir);
    if get_account_in_cache(&file, &key).await.is_none() {
        return Err("还没登录微软账号,到这个号的设置里点「登录微软账号」".into());
    }
    let opts = MicrosoftAccountOpts {
        cache_file: Some(file),
        ..Default::default()
    };
    match tokio::time::timeout(Duration::from_secs(30), Account::microsoft_with_opts(&key, opts)).await {
        Ok(Ok(account)) => Ok(account),
        Ok(Err(e)) => Err(format!("微软账号验证失败:{e}")),
        Err(_) => Err("微软登录过期了,到这个号的设置里重新点「登录微软账号」".into()),
    }
}
