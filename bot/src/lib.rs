//! 永恒挂机的机器人内核:基于 azalea,一个进程里跑多个账号。
//!
//! 界面层只和 [`engine::Engine`] 打交道:发 [`engine::Cmd`] 控制,读 [`state::Shared`] 拿状态。

pub mod config;
pub mod engine;
pub mod features;
pub mod items;
pub mod login;
pub mod microsoft;
pub mod netsqueeze;
pub mod runtime;
pub mod state;
