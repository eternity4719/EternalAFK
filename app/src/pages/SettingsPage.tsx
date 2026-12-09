import { styled } from "@linaria/react";
import { api, IS_ANDROID, IS_DESKTOP, IS_WEB, web, type AppConfig, type AppInfo } from "../ipc";
import { Button, Card, CardTitle, Field, Input, NumberInput, Switch } from "../components/ui";

const Grid = styled.div`
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(400px, 100%), 1fr));
  gap: 14px;
  align-items: start;

  .note {
    font-size: 12.5px;
    color: var(--text-3);
  }
`;

const DEFAULT_SERVER = "1.mcyyy.com";

export function SettingsPage({ config, info, onChange }: { config: AppConfig; info: AppInfo | undefined; onChange: (c: AppConfig) => void }) {
  const set = <K extends keyof AppConfig>(k: K, v: AppConfig[K]) => onChange({ ...config, [k]: v });
  return (
    <Grid>
      <Card>
        <CardTitle>服务器</CardTitle>
        <Field
          label="默认服务器"
          hint="号的设置里没单独填服务器的都连这个。哪个服务器都行:支持 26.1 客户端(或装了 ViaVersion)的就能进,开了正版验证的服务器,号要用微软正版登录。改了之后下次上线的号连新地址,已经在线的不受影响"
        >
          <Input value={config.server} style={{ width: 200 }} onChange={(e) => set("server", e.target.value.trim())} />
        </Field>
        {config.server !== DEFAULT_SERVER && (
          // 按钮上别直接写地址:写成「改回 1.mcyyy.com」像一个显示地址的标签,容易被当成看的点下去(2026-12-09 就这样被误切到正式服)
          <Field label="恢复默认地址" hint={`改回永恒世界服务器 ${DEFAULT_SERVER}`}>
            <Button size="small" onClick={() => set("server", DEFAULT_SERVER)}>
              恢复默认
            </Button>
          </Field>
        )}
        <Field label="掉线后多久重连(秒)" hint="在这个区间里随机取,服务器重启时别一窝蜂冲上去">
          <NumberInput value={config.reconnect_min_secs} min={3} max={600} onChange={(v) => set("reconnect_min_secs", v)} />
          <span style={{ color: "var(--text-3)" }}>到</span>
          <NumberInput value={config.reconnect_max_secs} min={3} max={900} onChange={(v) => set("reconnect_max_secs", v)} />
        </Field>
        <Field label="全部上线时,每个号间隔(秒)">
          <NumberInput value={config.stagger_secs} min={0} max={120} onChange={(v) => set("stagger_secs", v)} />
        </Field>
      </Card>
      <Card>
        <CardTitle>启动和窗口</CardTitle>
        <Field label="打开程序就全部上线" hint="勾了「参与全部上线」的号">
          <Switch checked={config.auto_start} onChange={(v) => set("auto_start", v)} />
        </Field>
        {IS_ANDROID ? (
          <>
            <div className="note">锁屏、切到别的应用、从最近任务里划掉,都会接着挂。</div>
            <Field label="退出程序" hint="所有号下线、统计存好再关掉。通知栏里那条通知上的「退出」也一样">
              <Button size="small" variant="danger" onClick={() => api.quitApp()}>
                退出
              </Button>
            </Field>
          </>
        ) : IS_WEB ? (
          <>
            <div className="note">网页关掉、电脑关机都不影响,挂机一直在服务器上跑。容器重启后,勾了「打开程序就全部上线」的话号会自己上线。</div>
            <Field label="退出登录" hint="这个浏览器要重新输密码才能进;挂机不受影响">
              <Button size="small" onClick={() => web.logout()}>
                退出登录
              </Button>
            </Field>
          </>
        ) : (
          <>
            <Field label="开机自动打开" hint="开机后直接缩在右下角托盘里挂机,不弹窗口">
              <Switch checked={config.launch_at_login} onChange={(v) => set("launch_at_login", v)} />
            </Field>
            <Field label="关窗口时缩到托盘" hint="关掉的话,点关闭就是退出,所有号一起下线">
              <Switch checked={config.close_to_tray} onChange={(v) => set("close_to_tray", v)} />
            </Field>
          </>
        )}
      </Card>
      {IS_DESKTOP && <DataCard info={info} />}
    </Grid>
  );
}

/** 电脑版才有:数据文件夹(安卓版的在应用私有目录里,别的应用打不开) */
function DataCard({ info }: { info: AppInfo | undefined }) {
  return (
    <Card>
      <CardTitle>数据</CardTitle>
      <Field label="数据文件夹" hint={info?.data_dir}>
        <Button size="small" onClick={() => api.openDataDir()}>
          打开
        </Button>
      </Field>
      <div className="note">
        配置、统计和日志都在这里。整个文件夹拷到别的电脑也能用,只是密码是按这台电脑加密的,换电脑要重新填。出了问题可以把里面的 log.txt 发给我们。
      </div>
    </Card>
  );
}
