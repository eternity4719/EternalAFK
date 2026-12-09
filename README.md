<div align="center">

<img src="app/src-tauri/icons/128x128.png" width="112" alt="永恒挂机"/>

# 永恒挂机 · EternalAFK

**免费、开源的我的世界多账号挂机工具**

不挑服务器 · 一个程序挂一堆号 · 站桩刷怪 · 自动钓鱼 · 电脑、安卓、Docker 都能用

[![最新版本](https://img.shields.io/github/v/release/eternity4719/EternalAFK?label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC&color=2dd4bf)](https://github.com/eternity4719/EternalAFK/releases/latest)
[![下载次数](https://img.shields.io/github/downloads/eternity4719/EternalAFK/total?label=%E4%B8%8B%E8%BD%BD&color=0ea5e9)](https://github.com/eternity4719/EternalAFK/releases)
[![平台](https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows%20%7C%20Android%20%7C%20Docker-475569)](#下载)
[![许可](https://img.shields.io/github/license/eternity4719/EternalAFK?label=%E8%AE%B8%E5%8F%AF&color=a855f7)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Azalea-dea584?logo=rust&logoColor=white)](https://github.com/azalea-rs/azalea)
[![Tauri](https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri&logoColor=white)](https://tauri.app)

[**⬇ 下载电脑版**](https://github.com/eternity4719/EternalAFK/releases/latest/download/EternalAFK-windows.exe) ·
[**⬇ 下载安卓版**](https://github.com/eternity4719/EternalAFK/releases/latest/download/EternalAFK-android.apk) ·
[**🐳 Docker 版**](#docker-版网页版) ·
[官网介绍](https://4.mcyyy.com/resources/afk) ·
[更新记录](https://github.com/eternity4719/EternalAFK/releases)

<img src="docs/images/accounts.webp" alt="账号总览" width="900"/>

</div>

---

## 为什么用它

<table>
<tr>
<td width="50%" valign="top">

### 🧩 一个程序,挂一堆号
所有号跑在同一个进程里、共用一份世界数据,挂十个号也不卡电脑。
每个号单独上线、下线、改设置,改了当场生效,不用重新登录。

</td>
<td width="50%" valign="top">

### 🛡️ 只做原版客户端做得到的事
出手节奏、攻击距离、转头和挥手都照原版来,
在装了 Grim 反作弊的服务器上实测零报警。

</td>
</tr>
<tr>
<td valign="top">

### 🌐 不挑服务器
离线登录、微软正版登录都支持,AuthMe 登录自动回填,掉线按随机延迟重连。
服务器装了 [NetSqueeze](https://github.com/eternity4719/NetSqueeze) 还会自动省流。

</td>
<td valign="top">

### 📱 电脑、手机、服务器都能挂
电脑版一个 exe 双击就用,关窗口缩到托盘接着挂;安卓版锁屏、切走都接着挂;
Docker 版放在云服务器、NAS 上全天挂,浏览器里操作。

</td>
</tr>
</table>

## 功能

- ⚔️ **站桩刷怪**:自动换上最好的武器,等蓄力满再出手;弹窗勾选打哪些生物(敌对、中立、动物、玩家都能选),能跳过驯服的、起名的、幼年的;武器快坏了自动换,换不了就停手
- 🏹 **弓、弩刷怪**:隔着一段距离射,练箭术、弩术;弓拉满再松手,弩自动装填,按箭的下坠算好抬多高,射不到的不射;箭用完了停手提示
- 🏃 **追怪模式**:竞技场、副本这类怪满场跑的地方,在设定半径内寻路追着打,没怪了走回原地
- 🎣 **自动钓鱼**:看到咬钩就收竿、太久不咬钩重抛;鱼竿快坏了换另一根,背包满了丢垃圾或者执行指令
- 🍖 **自动生存**:饿了挑最顶饱的吃;血太少自动下线保命;死了重生后执行指令
- 🤖 **自动化**:进服后执行指令、聊天出现关键字时执行指令、定时执行指令、一直没打到怪就回点
- 🖱️ **点菜单**:插件弹出的箱子、菜单直接显示在程序里,左键、右键、Shift 点和游戏里一样
- 📊 **状态面板**:血量、饱食、坐标、背包(物品图标、耐久)、周围地形图、带颜色的聊天记录;击杀和渔获按种类统计、按天画图
- 🔒 **本地数据**:配置、统计都存在这台设备上,账号密码加密保存

<details>
<summary><b>更多截图</b></summary>
<br/>

| 背包 | 周围地形 |
|:---:|:---:|
| <img src="docs/images/inventory.webp" alt="背包"/> | <img src="docs/images/map.webp" alt="周围地形"/> |

<p align="center"><img src="docs/images/stats.webp" alt="统计" width="700"/></p>

</details>

## 下载

| 平台 | 下载 | 要求 |
|---|---|---|
| 💻 **Windows** | [EternalAFK-windows.exe](https://github.com/eternity4719/EternalAFK/releases/latest/download/EternalAFK-windows.exe) | Windows 10 / 11,单个 exe,不用安装、不用装 Java |
| 🤖 **Android** | [EternalAFK-android.apk](https://github.com/eternity4719/EternalAFK/releases/latest/download/EternalAFK-android.apk) | 安卓 8 以上的 64 位手机 |
| 🐳 **Docker** | `ghcr.io/eternity4719/eternal-afk` | x86-64、arm64 的 Linux,用法见 [Docker 版](#docker-版网页版) |
| 🐧 **Linux** | [x64](https://github.com/eternity4719/EternalAFK/releases/latest/download/EternalAFK-server-linux-amd64) · [arm64](https://github.com/eternity4719/EternalAFK/releases/latest/download/EternalAFK-server-linux-arm64) | 不用 Docker 的话直接运行网页版程序,环境变量同 Docker 版 |

国内下载慢的话,到 [永恒世界官网](https://4.mcyyy.com/resources/afk) 下载,文件一样。
所有安装包都由 GitHub Actions 从对应版本的源码自动构建。

## 三步开挂

1. **填服务器**:要挂的不是默认的永恒世界(`1.mcyyy.com`),先到「设置」里改地址。
2. **加账号**:选「离线」填游戏名和 `/login` 密码,或者选「微软正版」在浏览器里登录;再选刷怪还是钓鱼。
3. **站好位置**:先用平时的客户端把号站到刷怪塔出怪口或者水边,退出游戏,回到永恒挂机点「上线」。

> 💡 **安卓版**第一次打开时,通知权限和「忽略电池优化」都点允许,不然锁屏一会儿系统就会把挂机断网。

> ⚠️ 挂机前请确认那个服务器允许挂机,不少服务器明令禁止。

## Docker 版(网页版)

放在云服务器、NAS、树莓派上全天挂,不占自己的电脑和手机。浏览器打开 `http://服务器地址:8080`,看到的就是同一套界面。

```bash
docker run -d --name eternal-afk --restart unless-stopped   -p 8080:8080 -v ./eternal-afk:/data   -e AFK_PASSWORD=换成你自己的密码   ghcr.io/eternity4719/eternal-afk
```

<details>
<summary><b>docker compose 写法</b></summary>

```yaml
services:
  eternal-afk:
    image: ghcr.io/eternity4719/eternal-afk
    restart: unless-stopped
    ports:
      - "8080:8080"
    volumes:
      - ./eternal-afk:/data
    environment:
      AFK_PASSWORD: 换成你自己的密码
```

</details>

| 环境变量 | 说明 |
|---|---|
| `AFK_PASSWORD` | **必填**,至少 6 位。网页登录密码,也用来加密存下来的账号密码;没设就不启动 |
| `AFK_PORT` | 端口,默认 8080 |
| `AFK_DATA` | 数据目录,默认 `/data`(配置、统计、正版登录令牌都在这,挂载出来就不会丢) |

- 服务器重启、容器重启后,勾了「打开程序就全部上线」的号会自己上线;`docker stop` 时会先让号下线、存好统计。
- 更新:`docker pull ghcr.io/eternity4719/eternal-afk` 后删掉旧容器、用同样的命令再起一个,数据目录不动就什么都不丢。
- 换了 `AFK_PASSWORD` 的话,原来存的账号密码解不开,进设置里重新填一下。
- 端口开到公网的话,密码设复杂一点;有条件的放在反向代理后面加 HTTPS。

## 能连哪些服务器

- **离线登录**:游戏名 + 服务器里 `/login` 用的密码(进服前的对话框、聊天里的 `/login` 都会自动填)。
- **微软正版**:和官方启动器一样,在浏览器里登录微软账号、确认登录码。令牌存在数据文件夹的 `microsoft.json`,别把数据文件夹发给别人。
- **版本**:按 26.1 的客户端进服。服务器是 26.1,或者装了 ViaVersion 这类兼容插件就行。

## 守规矩

挂机只做原版客户端做得到的事:

- 每次出手只打一只怪,只打看得见、够得着的,不隔墙;
- 攻击距离留余量:按服务器给的攻击距离(原版 3 格,有的服务器修为、装备会加)少 0.4 格打,正在远离、刚被横扫击退的再多留一点;
- 弓、弩照原版按住右键拉弓、松手射箭,先对准再松手;整条弹道上有方块挡着的不射;
- 先转头再出手,出手会挥手;受伤无敌时间里的怪不打;吃东西、开着界面的时候不打;
- 有攻击冷却的服务器上等蓄力满再打,蓄力按服务器发来的攻击速度算;
- 上报给服务器的客户端设置和真人一样。

## 架构

```mermaid
flowchart LR
    UI["界面<br/>React"] <-->|"命令 / 状态"| Shell["外壳<br/>Tauri 2 / 网页服务"]
    Shell <-->|"指令 / 状态"| Engine["引擎<br/>Azalea + Bevy ECS"]
    Engine <-->|"游戏协议"| Server[("Minecraft<br/>服务器")]
    Engine --- F["刷怪 · 追怪 · 钓鱼<br/>生存 · 自动化 · 统计"]
```

- 每个号是 ECS 里的一个实体,各项功能都是 Bevy 系统,一个 tick 里所有号一起跑;
- 界面只发指令、读状态,挂机逻辑全在 Rust 那边,电脑版、安卓版、Docker 版共用同一份代码(命令层在 `host/`);
- `vendor/` 里改了 Azalea 的几处协议和行为细节(改动处都标了「永恒挂机改动」,清单见 [`CLAUDE.md`](CLAUDE.md))。

## 从源码构建

需要 Rust nightly(`rust-toolchain.toml` 钉了版本,rustup 会自动装)和 Node.js。

```bash
cd app
npm install
npx tauri build --no-bundle                        # 电脑版:target/release/永恒挂机.exe
npx tauri android build --apk --target aarch64     # 安卓版(要 Android SDK、NDK、JDK 21)
cd .. && cargo build --release -p eternal-afk-server   # 网页版(先在 app 里 npm run build,界面会编进程序)
cargo build -p eternal-bot                         # 只编内核和命令行测试程序
```

安卓版没有签名配置(`app/src-tauri/gen/android/keystore.properties`)时出的是未签名的包。

**发版**:改 `app/src-tauri/tauri.conf.json` 的版本号、在 `.github/release-notes/` 写好这一版的说明,推到 master,
GitHub Actions 自动编好 exe、apk、Linux 程序和 Docker 镜像,发布 Release。

<details>
<summary><b>目录结构</b></summary>

| 目录 | 内容 |
|---|---|
| `bot/` | 机器人内核:多账号引擎、刷怪、钓鱼、生存、自动化、统计 |
| `app/src/` | 界面:React + TypeScript + Linaria |
| `host/` | 命令层:界面上每个操作对应一个方法,三端共用;配置存取 |
| `app/src-tauri/` | 电脑版、安卓版外壳:Tauri 命令转发;电脑版托盘、安卓版保活 |
| `server/` | 网页版(Docker 版):HTTP 接口、登录、界面编在程序里 |
| `vendor/` | 改过的 Azalea 两个子库 |
| `scripts/` | 生成物品图标、生物头像、程序图标的脚本 |
| `.github/` | 自动发版和每一版的更新说明 |

</details>

## 致谢

- [Azalea](https://github.com/azalea-rs/azalea):Rust 写的我的世界机器人库(MIT)
- [Tauri](https://tauri.app):电脑版和安卓版的程序外壳
- [minecraft-textures](https://github.com/destruc7i0n/minecraft-textures):物品图标(GPL-3.0)
- 物品和生物的中文名取自游戏的中文语言文件

Minecraft 是 Mojang 的商标,本项目与 Mojang、Microsoft 无关。

## 许可

[GPL-3.0](LICENSE)。任何人都能使用、修改、再发布;再发布修改版也必须以 GPL-3.0 公开源代码。

<div align="center">
<br/>
由 <a href="https://4.mcyyy.com">永恒世界服务器</a> 开发 · 默认地址 <code>1.mcyyy.com</code>,允许挂机刷怪和钓鱼,欢迎来玩
</div>
