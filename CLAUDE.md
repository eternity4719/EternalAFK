# 永恒挂机(EternalAFK)

永恒世界服务器出品的免费开源挂机端(GPL-3.0):多账号刷怪、钓鱼,Tauri 桌面程序,单个 exe。
2026-12-08 起做,起因是服务器玩家做的「158刷怪端」(同样基于 Azalea,伪装成真人客户端)从免费改收费。

## 常用命令

```
cargo build -p eternal-bot                    # 内核 + 命令行测试程序(target/debug/eternal-bot.exe)
cd app && npx tauri build --no-bundle          # 桌面程序发布版(target/release/永恒挂机.exe,不出安装包)
cd app && npx tsc --noEmit                     # 界面类型检查
cargo fmt -p eternal-bot -p eternal-host -p eternal-afk-server -p eternal-afk   # 改完 Rust 代码跑一下(规则在 rustfmt.toml,宽 140;别格式化 vendor)
python scripts/gen-items.py <26.1.id.json> <zh_cn.json>   # 重新生成物品图集和中文名(见脚本头注释)
```

- **安卓版**(2026-12-09 起):`cd app && npx tauri android build --apk --target aarch64`,出
  `app/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk`(约 37 MB,只编 arm64)。
  先设环境变量 `ANDROID_HOME=%LOCALAPPDATA%\Android\Sdk`、`NDK_HOME=<SDK>\ndk\30.0.14904198`、
  `JAVA_HOME=C:\Users\Administrator\.jdks\ms-21.0.11`,Gradle 要走代理(`GRADLE_OPTS` 带 127.0.0.1:7890)。全量约 8 分钟。
  给用户的包拷成 `D:\永恒挂机_安卓_v<版本>_<月日-时分>.apk`,旧的删掉:文件名不带编译时间时用户分不清新旧
  (2026-12-09 同名覆盖了三次,用户看到的一直是旧图标)。
  **签名用官网手机客户端那把**(用户 2026-12-09 定):`gen/android/keystore.properties` 直接指向
  `D:\projects\FoldCraftLauncher\mcyyy-key.jks`(别名 mcyyy,密码在 FCL 的 README-mcyyy.md),那边私有库里有备份;
  keystore.properties 不进本仓库(公开库,里面有密码),换电脑编要照这个重写一份。安卓专有的保活(前台服务 + 唤醒锁 + 电池白名单)在 `gen/android/.../AfkService.kt`、`MainActivity.kt`。
- **自动发版**:`.github/workflows/release.yml`。**不用打标签**(用户 2026-12-09 定):推 master 时 `tauri.conf.json` 的版本号
  在 GitHub 上还没有 Release,就编 Windows exe + 安卓 apk、建标签 v<版本>、直接发布(说明按提交自动生成);已发过的版本不编。
  发新版 = 写 `.github/release-notes/v<版本>.md`(更新公告,照 Vatrix 的格式:开头一句话概括,按主题分节写玩家能感觉到的变化,
  末尾下载表)+ 改 tauri.conf.json 的 version,一起提交推送(用户 2026-12-09 定「出更新公告,和 Vatrix 流程一样」)。
  只有改了 tauri.conf.json 的推送才触发;按标签判断发没发过。Actions 页手动跑只编不发。
  Release 上的文件名带版本号(`EternalAFK-v<版本>-windows.exe` / `-android.apk` / `-server-linux-amd64|arm64`,发布前一步改名;
  用户 2026-12-09 定),所以 README 的下载链接指向 `releases/latest` 页面、不用 `latest/download/固定文件名`;更新公告的下载表也照这个写。
  程序「关于」页显示的也是 tauri.conf.json 的版本,Cargo.toml / package.json 的版本不用管。
  安卓签名放仓库 Secrets(`ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD`,用户 2026-12-09 选的全自动方案)。
- 图标:`python scripts/gen-icon.py && cd app && npx tauri icon ../scripts/icon-manifest.json`,出电脑版各尺寸和安卓自适应图标
  (底、前景分开,前景按 432px 整数倍出,别让 tauri 缩糊);它顺带出的 `icons/icon.icns` 改动和 `icons/ios/` 丢掉。
- 工具链钉在 `nightly-2026-03-27`(Azalea 0.16 用了 generic_const_exprs 等 nightly 特性),别换浮动 nightly。
- 本机编译限 6 线程、空闲优先级(全局规矩);全量 release 约 3 分钟,增量 1 分钟。
- npm 默认镜像 npmmirror 同步慢,装不上就 `--registry=https://registry.npmjs.org/`(走代理)。

## 结构

- `bot/src/engine.rs`:**每个服务器一条线程、一个 Azalea swarm**(同一服务器的号共用一个 ECS 和一份世界数据),界面发 `Cmd` 控制、读 `Shared` 拿状态。
  不同服务器不能放一个 swarm:Azalea 的世界按维度名(`minecraft:overworld`)共用,后进服的号会直接拿前一个服的区块(chunks.rs 的
  「Skipping parsing chunk」优化)、看到别的服的实体,`WorldName` 又被几十处系统拿来查世界,改键不现实。
  `Engine` 里的 `Router` 按号的服务器(`AppConfig::server_key_of`,号自己填的优先,空着用默认,不分大小写)把指令分到各组,组按需起;
  改了号的服务器时还挂着的号留在原组(`placed` 记着),下线后原组 `release_moved` 把它交出去、旧实体打 `retired` 标记不再往界面写。
  某组地址解析失败时线程里 10 秒重试一次,期间的上线指令记在 `pending`,没号要连这个服了就退出;界面上的号名、删号由 Router 管,各组不碰。
  重连用 Azalea 的按实体 `AutoReconnectDelay`(每次掉线换随机延迟),手动停止时摘掉这个组件再断开。
- `bot/src/features/`:各功能是 Bevy 系统。出手、用物品的系统排在 `send_position` 之前(和原版 handleKeybinds 在 tick 开头一样)。
- `bot/src/login.rs`:客户端设置伪装、AuthMe 对话框回填(`authme:prejoin-login/submit` + `{password}`)、行为准则、聊天 /login 兜底。
- `bot/src/netsqueeze.rs` + `vendor/azalea-protocol/src/netsqueeze.rs`:NetSqueeze 握手和解压(协议见 D:\projects\NetSqueeze)。
- `host/`(eternal-host):**命令层,三端共用**。界面上每个操作是 `Host` 的一个方法,配置读写和校验在 `store.rs`;
  账号密码加密是 `Secrets` 接口,各端自己给实现(电脑版 DPAPI `dpapi:`、Docker 版 AES `aes:`、安卓不加密)。
  加新的界面操作:在 Host 加方法,再到 Tauri 的 `commands.rs` 和网页版的 `api.rs` 各加一行转发。
- `server/`(eternal-afk-server):网页版 / Docker 版。axum,`POST /api/<命令名>` 和 Tauri 命令同名同参数;
  `AFK_PASSWORD` 必填(登录 + 派生加密密钥),会话令牌只在内存里;界面(app/dist)用 rust-embed 编进程序,**编之前先 npm run build**。
  镜像不在 Docker 里编 Rust:Actions 上 x64、arm64 各在本架构 runner 编好程序,`Dockerfile` 只是装进 ubuntu:24.04(glibc 要和 runner 一致)。
  本机没有 Docker,改了服务端就在 Windows 上直接跑 `target/debug/eternal-afk-server.exe`(设 AFK_PASSWORD、AFK_PORT、AFK_DATA)用浏览器测。
- `app/src-tauri`:电脑版和安卓版共用 `lib.rs` 的 `run()`;命令转发到 Host,数据目录和 DPAPI 在 `store.rs`。
  只有电脑版的(托盘、开机自启、单实例、关窗缩托盘)在 `desktop.rs`,缺 WebView2 提示在 `webview2.rs`。
  只有安卓版的在 `android.rs`:**界面被划掉时 Tauri 会请求退出,必须 `prevent_exit`**(不拦进程就没了,前台服务也保不住);
  再打开时收 `ActivityRequested` 补主窗口;退出(设置页按钮、通知栏「退出」经 JNI `nativeQuit`)先 `Engine::shutdown` 落盘再结束。
  界面里按 `IS_DESKTOP` / `IS_ANDROID` / `IS_WEB`(ipc.ts)区分平台,全局样式按 `:root[data-platform="android"]`;
  **说明文字能用通用说法就别按平台分支**(用户 2026-12-09 骂过:密码说明写「加密存在这台设备上」就行,别三端各写一句)。

## vendor 里改了 Azalea 什么(改动处都标了「永恒挂机改动」)

升级 Azalea 时逐条核对上游修没修,没修的照搬过去:

1. **攻击包实体编号漏了 VarInt**(`azalea-protocol/.../s_attack.rs`):写成固定 4 字节,服务器读出的编号不对,攻击全部落空。
2. **按钮点击包的 NBT 缺长度前缀**(`custom_click_action`,原版 `lengthPrefixed(65536)`):AuthMe 对话框一提交就被踢。
3. **NetSqueeze 解压**:读包层看到配置阶段的 `netsqueeze:enable` 就切到「帧长 + 共享 raw deflate 流」格式。
4. **攻击后减速**(`azalea-client/.../attack.rs`):原版只在疾跑攻击/带击退时才 ×0.6、取消疾跑,Azalea 每次都减,挨打被击退时 Grim 报 Simulation。
5. **DNS**(`azalea-protocol/src/resolve.rs`):
   - 读不到系统 DNS 设置(安卓没有 /etc/resolv.conf)时原版退到 Google DNS,国内常连不上,改成阿里、腾讯公共 DNS 在前。
   - SRV 查询加 3 秒超时,系统 DNS 没回应再问公共 DNS,都不行按填的地址连(2026-12-09 玩家报:默认地址查 SRV 每次卡 80 秒报解析失败,
     有的路由器、加速器不回应 SRV;默认地址的 SRV 指向 `mcip` 那个域名的 25566 端口,玩家手填那个就好了)。
   - 查 IP 先走系统解析(和原版客户端、浏览器一样认系统 DNS、hosts、代理软件),不行再用 hickory。
6. **物品组件里的 ItemStackTemplate**(`azalea-inventory`,`slot.rs` 的 `read_template` + components 里 4 个手写编解码):
   26.1 起 `container`(潜影盒,每格前多一个有无布尔)、`bundle_contents`、`charged_projectiles`、`use_remainder` 里的物品是
   「物品、数量、组件」,Azalea 0.16 按 ItemStack「数量、物品、组件」读。收纳袋、弩长度碰巧一样,只是读错;潜影盒直接错位,
   **整个背包包解不出来被丢掉,界面上背包是空的**(2026-12-13 玩家报,背包里带潜影盒的号上线就这样)。
   解包失败 Azalea 只记一行 `Error reading packet ...` 就丢包、连接照常,背包/格子包解不出来先查这个;`cargo test -p azalea-inventory --test templates`。
7. **按 NBT 发的组件、漏读的字段**(`azalea-inventory/src/components/mod.rs`,同样是错一个字节整个背包就空;2026-12-23 玩家报上了弦的弩):
   - 服务端 `DataComponents.java` 里**没写 `networkSynchronized` 的组件一律按 NBT 发**:`intangible_projectile`(多重射击、无限上弦的箭带着,
     Azalea 当 0 字节读)、`recipes`(知识之书)、`lock`。
   - `bees` 每只蜜蜂前面漏了实体类型(带蜜蜂的蜂箱、蜂巢);`can_break`/`can_place_on` 末尾漏了组件条件(只认空的,带条件的仍报错);
     `EquipmentSlotGroup` 漏了 saddle;`ItemUseAnimation` 漏了 bundle、spear。
   - 当天把 110 个组件对过服务端编码。知道但没改的(正常玩不到):`equippable` 和 `play_sound` 用自定义音效、`damage_type` 组件是 0 号伤害类型。

## 踩过的坑(都已处理,改相关代码前先看)

- **客户端设置要伪装成真人**:Azalea 默认英文 + 不出现在服务器列表,XAFK 认这个组合,认出来只发聊天和钓鱼的包,刷怪和地形图全废。
  重连复用实体、组件早就在,只看 `Added` 不够,要看 `Changed`(实测重连后被认出来过)。
- **重生后死亡标记不摘**:Azalea 血量归零时延后插 `Dead`,重生包同一帧先摘、插入随后生效,`Dead` 一直挂着。`features/mod.rs` 的 `revive_local_player` 兜底。
- **别的实体没有 Dead 标记**:击杀靠听实体事件 3(死亡)。
- **ECS 里有残留的旧实体**:重生、传送、重连后,号已经不追踪的实体还在。刷怪只挑这个号 `EntityIdIndex` 里有的,界面统计看 `LoadedBy`。
- **两个号站一起、一个重连后,准星前面多一个旧实体**:Azalea 的右键按准星结果只发一个包(对实体就只发右键实体),
  抛竿再也抛不出去。抛竿、吃东西改为直接发 `ServerboundUseItem`(`runtime::use_held_item`),原版右键没起作用时也会补发这个包。
- **切格子和使用不能同一轮**:切快捷栏的包 Azalea 在 tick 里稍后发,吃东西先切格子、下一轮再吃。
- **Grim Reach**:怪在动、会被击退,服务器那边的位置比我们看到的远一两 tick 的路。实测按 2.8 偶尔报 3.02~3.07,
  现在默认 2.6,远离中的按速度、横扫波及的多留 0.5,受伤无敌中的不打;测试服 12 只僵尸 2 分钟零报警。主服 Grim 的 Reach 一次就推送报警,别放宽。
- **Azalea 没实现被实体推挤**:永恒世界关了玩家碰撞(服务端也不推玩家,Canvas 本地补丁 #33),所以没事;换到开着碰撞的服务器,怪贴身会让 Grim 报 Simulation。
- 偶发:两个号连着上线时有一次第二个号卡在登录阶段 30 秒被踢(Took too long to log in),自动重连兜住了,没再复现。

## 测试

- 本机测试用仓库根的 `dev-server.txt`(不进仓库,测试服地址和测试号在里面)。
  `dev-server.txt` 第一行服务器,之后每行「游戏名 密码 模式」,命令行测试程序读它;`AFK_SECS` 控制跑多久,`AFK_LOG` 调日志级别。
- 测试场地:测试服出生点是个大领地(禁止非成员打怪),在领地外 (-1505~-1485, 100, -585~-565) 搭了石头平台、玻璃围栏和水池,
  钓鱼号站 (-1495.5, 101, -575) 朝西(yaw 90、pitch 30),刷怪号站 (-1490, 101, -575),控制台 summon 僵尸。
- 给测试服控制台发命令走面板 API(做法照 `D:\projects\server-tools\reload.ps1`)。查 Grim 报警看测试服 latest.log 的 `Grim »` 行。
- 桌面程序的日志在数据目录 `log.txt`,`AFK_LOG` 环境变量同样能调。
