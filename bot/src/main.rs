//! 开发用的命令行测试程序:读仓库根的 dev-server.txt(服务器、账号、密码各一行),连上去打印聊天。

use azalea::prelude::*;
use eternity_bot::{
    login::{LoginPlugin, Passwords},
    netsqueeze::NetSqueezePlugin,
};

#[tokio::main]
async fn main() -> AppExit {
    tracing_subscriber::fmt().with_env_filter("info,azalea=info").init();
    let dev = std::fs::read_to_string("dev-server.txt").expect("缺 dev-server.txt");
    let mut lines = dev.lines().map(str::trim);
    let server = lines.next().unwrap().to_owned();
    let name = lines.next().unwrap().to_owned();
    let password = lines.next().unwrap().to_owned();

    let passwords = Passwords::default();
    passwords.0.write().insert(name.to_lowercase(), password);

    ClientBuilder::new()
        .add_plugins((LoginPlugin { passwords }, NetSqueezePlugin))
        .set_handler(handle)
        .start(Account::offline(&name), server.as_str())
        .await
}

#[derive(Default, Clone, Component)]
struct State;

async fn handle(_bot: Client, event: Event, _state: State) -> anyhow::Result<()> {
    match event {
        Event::Chat(m) => println!("[聊天] {}", m.message().to_ansi()),
        Event::Login => println!("[进服] 已进入游戏"),
        Event::Disconnect(reason) => println!("[断开] {reason:?}"),
        _ => {}
    }
    Ok(())
}
