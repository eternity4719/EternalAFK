<div align="center">

<img src="app/src-tauri/icons/128x128.png" width="96" alt="永恒挂机"/>

# 永恒挂机

**免费、开源的我的世界多账号挂机工具:不挑服务器,刷怪、钓鱼,一个程序挂一堆号。**

由 [永恒世界服务器](https://4.mcyyy.com) 开发。默认地址填的是我们的服务器 `1.mcyyy.com`(允许挂机,欢迎来玩),
在设置里换成任何服务器都行。

</div>

---

## 能做什么

- **多账号**:一个程序挂任意多个号,所有号共用一份世界数据,很省内存。每个号单独上线、下线、改设置,改了当场生效。
- **站桩刷怪**:自动换上最好的武器,轮流打范围里的怪;弹窗勾选打哪些生物(敌对、中立、动物、玩家都能选),能跳过驯服的/起名的/幼年的。
- **自动钓鱼**:抛竿、看到咬钩就收、太久没咬钩重抛;鱼竿快坏了自动换另一根,背包满了丢垃圾或执行指令。
- **生存**:饿了自动吃(挑最顶饱的),血太少可以自动下线保命,死了重生后执行指令。
- **自动化**:进服后执行指令、聊天关键字触发指令、定时指令、刷怪时一直没打到怪就回点。
- **登录**:自动回填 AuthMe 登录(进服前的对话框和聊天里的 /login 都支持);掉线按随机延迟自动重连。
- **看得清楚**:每个号的血量、饱食、坐标、手上的东西、背包(带物品图标)、周围地形图(怪、玩家、掉落物)、聊天记录;
  击杀按怪物种类、渔获按物品分开统计,按天画图,存在本机。
- **省流**:服务器装了 [NetSqueeze](https://github.com/eternity4719/NetSqueeze) 的话,自动用它的流式压缩。
- **电脑版**:一个 exe 双击就用,不用安装、不用装 Java;关窗口缩到托盘接着挂,可以开机自动挂机。
- **安卓版**:功能和电脑版一样;锁屏、切到别的应用、从最近任务里划掉都接着挂,通知栏里那条通知上点「退出」才结束。

## 能连哪些服务器

- **离线登录的服务器**:填游戏名和服务器里 `/login` 用的密码。
- **正版验证的服务器**:加号时选「微软正版」,和官方启动器一样在浏览器里登微软账号、确认一串登录码。登好的令牌存在数据文件夹的 `microsoft.json`,别把数据文件夹发给别人。
- **版本**:程序按 26.1 版本的客户端进服。服务器是 26.1,或者装了 ViaVersion 这类兼容插件,就能进。
- 挂机前请确认那个服务器允许挂机,不少服务器明令禁止。

## 守规矩

挂机只做原版客户端做得到的事,不会触发服务器的反作弊(Grim、XAntiHack 实测零报警):

- 每次出手只打一只怪(原版一次点击只打准星对着的那个);只打看得见的,不隔墙;
- 距离留余量:原版上限 3 格,默认按 2.6 格打,正在远离的、可能被横扫击退的再多留一点;
- 先转头再出手,出手会挥手;受伤无敌时间里的怪不打(打了没伤害);吃东西的时候不打;
- 上报给服务器的客户端设置和真人一样(中文、视距 10)。

## 下载和使用

到 [永恒世界官网](https://4.mcyyy.com/resources/afk) 或本仓库的 [Releases](https://github.com/eternity4719/EternalAFK/releases) 下载:
电脑用 exe,双击运行;安卓手机装 apk(只支持 64 位手机,安卓 8 以上),第一次打开时通知权限和「忽略电池优化」都点允许,
不然锁屏一会儿就会被系统断网。

1. 要挂别的服务器,先在「设置」里改服务器地址;
2. 点「添加账号」,填游戏名和服务器的登录密码;
3. 先用正常客户端把号站到刷怪塔的出怪口 / 水边,对好方向,退出游戏;
4. 回到永恒挂机点「上线」。

配置、统计和日志存在 exe 旁边的「永恒挂机数据」文件夹(放在写不进去的位置时改存 `%APPDATA%\EternalAFK`)。
密码用 Windows 的 DPAPI 加密,只有这台电脑的这个 Windows 用户解得开。

电脑版需要 Windows 10/11 和 WebView2 运行时(Win11 自带,Win10 绝大多数已经有;没有的话程序会提示去哪下载)。

## 从源码构建

需要 Rust nightly(仓库里的 `rust-toolchain.toml` 钉了版本,rustup 会自动装)和 Node.js。

```bash
cd app
npm install
npx tauri build --no-bundle   # 产物:target/release/永恒挂机.exe
```

安卓版:装好 Android SDK、NDK 和 JDK 21,设好 `ANDROID_HOME`、`NDK_HOME`,然后 `npx tauri android build --apk --target aarch64`。
没有签名配置(`app/src-tauri/gen/android/keystore.properties`)时出的是未签名的包。

只编机器人内核和命令行测试程序:`cargo build -p eternal-bot`。

发版:改 `app/src-tauri/tauri.conf.json` 里的版本号推到 master,GitHub Actions 自动编好 exe 和 apk、发布 Release
(见 `.github/workflows/release.yml`;版本号没变的推送不会编)。

## 目录

| 目录 | 内容 |
|---|---|
| `bot/` | 机器人内核:多账号引擎、刷怪、钓鱼、生存、自动化、统计 |
| `app/` | 桌面程序:Tauri 2 + React,界面在 `app/src`,胶水层在 `app/src-tauri` |
| `vendor/` | 改过的 Azalea 两个子库(修了几处协议和行为问题,见 `CLAUDE.md`) |
| `scripts/` | 生成物品图标图集、程序图标的脚本 |

## 致谢

- [Azalea](https://github.com/azalea-rs/azalea):Rust 写的我的世界机器人库(MIT)。
- [minecraft-textures](https://github.com/destruc7i0n/minecraft-textures):物品图标(GPL-3.0)。
- 物品和生物的中文名取自游戏的中文语言文件。Minecraft 是 Mojang 的商标,本项目与 Mojang 无关。

## 许可

[GPL-3.0](LICENSE)。任何人都能使用、修改、再发布;再发布修改版也必须以 GPL-3.0 公开源代码。
