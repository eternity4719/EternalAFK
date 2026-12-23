//! 开发用的命令行测试程序:读仓库根的 dev-server.txt(第一行默认服务器,之后每行一个号:游戏名 密码 模式 [这个号单独连的服务器]),
//! 用引擎把所有号连上去,每 5 秒打印一次状态;跑满 AFK_SECS 秒(默认 60)退出。日志级别用 AFK_LOG 调。

use std::time::Duration;

use eternal_bot::{
    config::{AccountConfig, AppConfig, Mode},
    engine::{Cmd, Engine},
};

fn main() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("AFK_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,azalea=warn,azalea_client=error,azalea_protocol=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let dev = std::fs::read_to_string("dev-server.txt").expect("缺 dev-server.txt");
    let mut lines = dev.lines().map(str::trim).filter(|l| !l.is_empty());
    let server = lines.next().unwrap().to_owned();
    let accounts: Vec<AccountConfig> = lines
        .map(|l| {
            let mut parts = l.split_whitespace();
            let name = parts.next().unwrap().to_owned();
            let password = parts.next().unwrap_or("").to_owned();
            let mode = match parts.next().unwrap_or("farm") {
                "fish" => Mode::Fish,
                "idle" => Mode::Idle,
                _ => Mode::Farm,
            };
            AccountConfig {
                name,
                password,
                mode,
                server: parts.next().unwrap_or("").to_owned(),
                ..Default::default()
            }
        })
        .collect();
    let names: Vec<String> = accounts.iter().map(|a| a.name.clone()).collect();
    let secs: u64 = std::env::var("AFK_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);

    let config = AppConfig {
        server,
        accounts,
        stagger_secs: 3,
        ..Default::default()
    };
    let engine = Engine::start(config, std::env::temp_dir().join("eternal-afk-dev"));
    std::thread::sleep(Duration::from_secs(1));
    engine.send(Cmd::StartAll);

    let mut seen = vec![0u64; names.len()];
    for _ in 0..secs / 5 {
        std::thread::sleep(Duration::from_secs(5));
        for (i, name) in names.iter().enumerate() {
            if let Some(v) = engine.shared.views.read().get(&name.to_lowercase()) {
                let held = v.inventory.get(36 + v.held_slot as usize).map(|s| s.id.clone()).unwrap_or_default();
                let bag = v.inventory.iter().filter(|s| !s.id.is_empty()).count();
                println!(
                    "[状态 {name}] {:?} {} | {} | 手上第 {} 格 {held} | 背包 {bag} 格有东西 | {:?} 朝 {:.0}/{:.0} | 血 {:.0} 饱食 {} | 击杀 {} 渔获 {} | 怪 {} 人 {} | 提示 {:?}",
                    v.status,
                    v.status_text,
                    v.activity,
                    v.held_slot,
                    v.pos.map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]),
                    v.yaw,
                    v.pitch,
                    v.health,
                    v.food,
                    v.kills,
                    v.catches,
                    v.mobs_near,
                    v.players_near.len(),
                    v.warnings
                );
            }
            for line in engine.shared.logs.lock().since(name, seen[i]) {
                seen[i] = line.seq;
                println!("[{name} {} {}] {}", line.time, line.kind, line.text);
            }
        }
    }
    engine.send(Cmd::Shutdown(None));
    std::thread::sleep(Duration::from_secs(1));
}
