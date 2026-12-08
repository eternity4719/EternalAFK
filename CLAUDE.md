# 永恒挂机(EternityAFK)

永恒世界服务器出品的免费开源挂机端(GPL-3.0):多账号刷怪、钓鱼,Tauri 桌面程序,单个 exe。
2026-12-08 起做,起因是服务器玩家做的「158刷怪端」(同样基于 Azalea,伪装成真人客户端)从免费改收费。

## 常用命令

```
cargo build -p eternity-bot                    # 内核 + 命令行测试程序(target/debug/eternity-bot.exe)
cd app && npx tauri build --no-bundle          # 桌面程序发布版(target/release/永恒挂机.exe,不出安装包)
cd app && npx tsc --noEmit                     # 界面类型检查
python scripts/gen-items.py <26.1.id.json> <zh_cn.json>   # 重新生成物品图集和中文名(见脚本头注释)
```

- 工具链钉在 `nightly-2026-03-27`(Azalea 0.16 用了 generic_const_exprs 等 nightly 特性),别换浮动 nightly。
- 本机编译限 6 线程、空闲优先级(全局规矩);全量 release 约 3 分钟,增量 1 分钟。
- npm 默认镜像 npmmirror 同步慢,装不上就 `--registry=https://registry.npmjs.org/`(走代理)。

## 结构

- `bot/src/engine.rs`:一条线程跑 Azalea 的 swarm(所有号共用一个 ECS 和一份世界数据),界面发 `Cmd` 控制、读 `Shared` 拿状态。
  重连用 Azalea 的按实体 `AutoReconnectDelay`(每次掉线换随机延迟),手动停止时摘掉这个组件再断开。
- `bot/src/features/`:各功能是 Bevy 系统。出手、用物品的系统排在 `send_position` 之前(和原版 handleKeybinds 在 tick 开头一样)。
- `bot/src/login.rs`:客户端设置伪装、AuthMe 对话框回填(`authme:prejoin-login/submit` + `{password}`)、行为准则、聊天 /login 兜底。
- `bot/src/netsqueeze.rs` + `vendor/azalea-protocol/src/netsqueeze.rs`:NetSqueeze 握手和解压(协议见 D:\projects\NetSqueeze)。
- `app/src-tauri`:命令转发、配置存取(`store.rs`,密码 DPAPI)、托盘、开机自启、单实例、缺 WebView2 提示。

## vendor 里改了 Azalea 什么(改动处都标了「永恒挂机改动」)

升级 Azalea 时逐条核对上游修没修,没修的照搬过去:

1. **攻击包实体编号漏了 VarInt**(`azalea-protocol/.../s_attack.rs`):写成固定 4 字节,服务器读出的编号不对,攻击全部落空。
2. **按钮点击包的 NBT 缺长度前缀**(`custom_click_action`,原版 `lengthPrefixed(65536)`):AuthMe 对话框一提交就被踢。
3. **NetSqueeze 解压**:读包层看到配置阶段的 `netsqueeze:enable` 就切到「帧长 + 共享 raw deflate 流」格式。
4. **攻击后减速**(`azalea-client/.../attack.rs`):原版只在疾跑攻击/带击退时才 ×0.6、取消疾跑,Azalea 每次都减,挨打被击退时 Grim 报 Simulation。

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
- **Azalea 没实现被实体推挤**:本服关了玩家碰撞(服务端也不推玩家,Canvas 本地补丁 #33),所以没事;换到开着碰撞的服务器,怪贴身会让 Grim 报 Simulation。
- 偶发:两个号连着上线时有一次第二个号卡在登录阶段 30 秒被踢(Took too long to log in),自动重连兜住了,没再复现。

## 测试

- 本机测试用仓库根的 `dev-server.txt`(不进仓库,测试服地址和测试号在里面)。
  `dev-server.txt` 第一行服务器,之后每行「游戏名 密码 模式」,命令行测试程序读它;`AFK_SECS` 控制跑多久,`AFK_LOG` 调日志级别。
- 测试场地:测试服出生点是个大领地(禁止非成员打怪),在领地外 (-1505~-1485, 100, -585~-565) 搭了石头平台、玻璃围栏和水池,
  钓鱼号站 (-1495.5, 101, -575) 朝西(yaw 90、pitch 30),刷怪号站 (-1490, 101, -575),控制台 summon 僵尸。
- 给测试服控制台发命令走面板 API(做法照 `D:\projects\server-tools\reload.ps1`)。查 Grim 报警看测试服 latest.log 的 `Grim »` 行。
- 桌面程序的日志在数据目录 `log.txt`,`AFK_LOG` 环境变量同样能调。
