//! 开发用的命令行测试程序:读仓库根的 dev-server.txt(服务器、账号、密码、模式各一行),
//! 用引擎连上去,每 5 秒打印一次状态;跑满 AFK_SECS 秒(默认 60)退出。

use std::time::Duration;

use eternity_bot::{
    config::{AccountConfig, AppConfig, Mode},
    engine::{Cmd, Engine},
};

fn main() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("AFK_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,azalea=warn,azalea_client=error,azalea_protocol=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let dev = std::fs::read_to_string("dev-server.txt").expect("缺 dev-server.txt");
    let mut lines = dev.lines().map(str::trim);
    let server = lines.next().unwrap().to_owned();
    let name = lines.next().unwrap().to_owned();
    let password = lines.next().unwrap().to_owned();
    let mode = match lines.next().unwrap_or("farm") {
        "fish" => Mode::Fish,
        "idle" => Mode::Idle,
        _ => Mode::Farm,
    };
    let secs: u64 = std::env::var("AFK_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);

    let config = AppConfig {
        server,
        accounts: vec![AccountConfig { name: name.clone(), password, mode, ..Default::default() }],
        ..Default::default()
    };
    let engine = Engine::start(config, std::env::temp_dir().join("eternity-afk-dev"));
    std::thread::sleep(Duration::from_secs(1));
    engine.send(Cmd::Start(name.clone()));

    let mut seen = 0;
    for _ in 0..secs / 5 {
        std::thread::sleep(Duration::from_secs(5));
        let views = engine.shared.views.read();
        if let Some(v) = views.get(&name.to_lowercase()) {
            println!(
                "[状态] {:?} {} | {} | {:?} | 血 {:.0}/{:.0} 饱食 {} | 击杀 {} 攻击 {} 渔获 {} | 附近怪 {} 人 {} | tps {:.1} ping {} | 提示 {:?}",
                v.status,
                v.status_text,
                v.activity,
                v.pos.map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]),
                v.health,
                v.max_health,
                v.food,
                v.kills,
                v.attacks,
                v.catches,
                v.mobs_near,
                v.players_near.len(),
                v.tps,
                v.ping,
                v.warnings
            );
            let held = v.inventory.get(36 + v.held_slot as usize).map(|s| s.id.clone()).unwrap_or_default();
            println!("[背包] 手上 {held},非空格 {}", v.inventory.iter().filter(|s| !s.id.is_empty()).count());
        }
        drop(views);
        for line in engine.shared.logs.lock().since(&name, seen) {
            seen = line.seq;
            println!("[{} {}] {}", line.time, line.kind, line.text);
        }
    }
    engine.send(Cmd::Shutdown);
    std::thread::sleep(Duration::from_secs(1));
}
