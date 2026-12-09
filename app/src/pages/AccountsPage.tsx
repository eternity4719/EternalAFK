import { useState } from "react";
import { styled } from "@linaria/react";
import { api, type AccountConfig, type AuthKind, type BotView, type Mode } from "../ipc";
import { direction, duration, num } from "../lib/format";
import { MicrosoftLogin } from "../components/MicrosoftLogin";
import { Button, CardTitle, Dialog, Empty, Field, Input, Meter, Segmented, Tag } from "../components/ui";

const Page = styled.div`
  display: flex;
  flex-direction: column;
  gap: 14px;
`;

const Toolbar = styled.div`
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;

  /* 不许被右边的按钮挤窄(手机上挤成一字一行竖着排),放不下就让按钮换到下一行 */
  .summary {
    flex: 1 0 auto;
    white-space: nowrap;
    display: flex;
    gap: 18px;
    font-size: 13px;
    color: var(--text-2);
  }

  @media (max-width: 640px) {
    .summary {
      flex-basis: 100%;
    }
  }

  .summary b {
    color: var(--text);
    font-family: var(--mono);
    margin-left: 4px;
  }
`;

const Grid = styled.div`
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(300px, 100%), 1fr));
  gap: 12px;
`;

const BotCard = styled.article`
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 13px 14px;
  border: 1px solid var(--border);
  border-radius: var(--radius-l);
  background: var(--surface-panel);
  box-shadow: var(--highlight), var(--shadow-panel);
  animation: afk-rise 360ms var(--ease) both;
  cursor: pointer;
  transition: border-color 160ms var(--ease), transform 160ms var(--ease);

  &:hover {
    border-color: var(--border-hover);
    transform: translateY(-1px);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .name {
    flex: 1;
    min-width: 0;
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    flex: none;
    background: var(--text-3);
  }

  .dot[data-s="online"] {
    background: var(--success);
    box-shadow: 0 0 8px rgba(74, 222, 128, 0.7);
  }

  .dot[data-s="connecting"],
  .dot[data-s="reconnecting"] {
    background: var(--warn);
    animation: afk-pulse 1.2s infinite;
  }

  .status {
    font-size: 12.5px;
    color: var(--text-2);
    min-height: 19px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .nums {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }

  .nums div {
    padding: 6px 8px;
    border-radius: var(--radius);
    background: rgba(7, 12, 18, 0.5);
  }

  .nums span {
    display: block;
    font-size: 11px;
    color: var(--text-3);
  }

  .nums b {
    font-family: var(--mono);
    font-size: 15px;
    font-weight: 600;
  }

  .warn {
    font-size: 12px;
    color: var(--warn);
  }

  .foot {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 11.5px;
    color: var(--text-3);
  }

  .foot .grow {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
`;

const MODE_LABEL: Record<string, string> = { farm: "刷怪", fish: "钓鱼", idle: "只挂着" };
const STATUS_LABEL: Record<string, string> = { offline: "离线", connecting: "连接中", online: "在线", reconnecting: "等待重连" };

function statusLine(v: BotView): string {
  if (v.status === "online") return v.activity || "在线";
  if (v.status_text) return `${STATUS_LABEL[v.status]} · ${v.status_text}`;
  return STATUS_LABEL[v.status];
}

export function AccountsPage({
  views,
  config,
  onOpen,
  onAdd,
}: {
  views: BotView[];
  config: { accounts: AccountConfig[] };
  onOpen: (name: string) => void;
  onAdd: (a: AccountConfig) => Promise<void>;
}) {
  const [adding, setAdding] = useState(false);
  const online = views.filter((v) => v.status === "online").length;
  const killsPerMin = views.reduce((a, v) => a + (v.status === "online" ? v.kills_per_min : 0), 0);
  const catches = views.reduce((a, v) => a + v.catches, 0);
  const modeOf = (name: string) => config.accounts.find((a) => a.name === name)?.mode ?? "farm";
  const isMicrosoft = (name: string) => config.accounts.find((a) => a.name === name)?.auth === "microsoft";
  /** 单独填了服务器的号,卡片上标出来 */
  const ownServer = (name: string) => config.accounts.find((a) => a.name === name)?.server ?? "";

  return (
    <Page>
      <Toolbar>
        <div className="summary">
          <span>
            在线<b>{online}</b> / {views.length}
          </span>
          <span>
            每分钟击杀<b>{num(killsPerMin)}</b>
          </span>
          <span>
            累计渔获<b>{num(catches)}</b>
          </span>
        </div>
        <Button onClick={() => api.startAll()} disabled={!views.length}>
          全部上线
        </Button>
        <Button onClick={() => api.stopAll()} disabled={!online}>
          全部下线
        </Button>
        <Button variant="primary" onClick={() => setAdding(true)}>
          添加账号
        </Button>
      </Toolbar>

      {views.length === 0 ? (
        <Empty>
          还没有账号。点右上角「添加账号」,填游戏名和服务器的登录密码就能开始挂机。
          <br />
          一个程序可以挂很多个号,还能分别挂在不同的服务器上;同一个服务器的号共用一份世界数据,很省内存。
        </Empty>
      ) : (
        <Grid>
          {views.map((v) => {
            const busy = v.status !== "offline";
            const mode = modeOf(v.name);
            return (
              <BotCard key={v.name} onClick={() => onOpen(v.name)}>
                <div className="head">
                  <span className="dot" data-s={v.status} />
                  <span className="name">{v.name}</span>
                  {isMicrosoft(v.name) && <Tag data-tone="success">正版</Tag>}
                  <Tag data-tone={mode === "fish" ? "accent" : mode === "farm" ? "danger" : undefined}>{MODE_LABEL[mode]}</Tag>
                  <Button
                    size="small"
                    variant={busy ? undefined : "primary"}
                    onClick={(e) => {
                      e.stopPropagation();
                      if (busy) api.stop(v.name);
                      else api.start(v.name);
                    }}
                  >
                    {busy ? "下线" : "上线"}
                  </Button>
                </div>
                <div className="status">{statusLine(v)}</div>
                {ownServer(v.name) && <div className="status">服务器 {ownServer(v.name)}</div>}
                {v.status === "online" && (
                  <>
                    <Meter name="血量" value={v.health} max={v.max_health || 20} color="#f87171" text={`${v.health.toFixed(0)} / ${(v.max_health || 20).toFixed(0)}`} />
                    <Meter name="饱食" value={v.food} max={20} color="#fbbf24" text={`${v.food} / 20`} />
                  </>
                )}
                <div className="nums">
                  {mode === "fish" ? (
                    <>
                      <div>
                        <span>渔获</span>
                        <b>{num(v.catches)}</b>
                      </div>
                      <div>
                        <span>每小时</span>
                        <b>{num(v.catches_per_hour)}</b>
                      </div>
                    </>
                  ) : (
                    <>
                      <div>
                        <span>击杀</span>
                        <b>{num(v.kills)}</b>
                      </div>
                      <div>
                        <span>每分钟</span>
                        <b>{num(v.kills_per_min)}</b>
                      </div>
                    </>
                  )}
                  <div>
                    <span>在线</span>
                    <b style={{ fontSize: 13 }}>{v.status === "online" ? duration(v.online_secs) : "—"}</b>
                  </div>
                </div>
                {v.warnings.map((w) => (
                  <div className="warn" key={w}>
                    ⚠ {w}
                  </div>
                ))}
                {v.status === "online" && (
                  <div className="foot">
                    <span className="grow">
                      {v.pos ? `${v.pos.map(Math.floor).join(", ")}` : ""}
                      {v.players_near.length ? ` · 附近 ${v.players_near.map((p) => `${p.name}(${Math.round(p.distance)}格${direction(p.bearing)})`).join("、")}` : ""}
                    </span>
                    <span>延迟 {v.ping}ms</span>
                    {v.tps > 0 && <span>TPS {v.tps.toFixed(1)}</span>}
                  </div>
                )}
              </BotCard>
            );
          })}
        </Grid>
      )}
      {adding && <AddDialog existing={config.accounts.map((a) => a.name.toLowerCase())} onClose={() => setAdding(false)} onAdd={onAdd} />}
    </Page>
  );
}

function AddDialog({ existing, onClose, onAdd }: { existing: string[]; onClose: () => void; onAdd: (a: AccountConfig) => Promise<void> }) {
  const [auth, setAuth] = useState<AuthKind>("offline");
  const [name, setName] = useState("");
  const [msName, setMsName] = useState("");
  const [password, setPassword] = useState("");
  const [mode, setMode] = useState<Mode>("farm");
  const [error, setError] = useState("");
  const submit = async () => {
    const n = auth === "microsoft" ? msName : name.trim();
    if (auth === "microsoft" && !n) return setError("先登录微软账号");
    if (!/^[A-Za-z0-9_]{1,16}$/.test(n)) return setError("游戏名只能用英文字母、数字、下划线,最多 16 个字");
    if (existing.includes(n.toLowerCase())) return setError("这个号已经加过了");
    try {
      await onAdd({ ...(await api.defaultAccount()), name: n, auth, password, mode });
      onClose();
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <Dialog onClose={onClose}>
      <CardTitle>添加账号</CardTitle>
      <Field label="登录方式" hint={auth === "offline" ? "只填名字就能进,给没开正版验证的服务器用" : "开了正版验证的服务器要用这个,得有买了 Minecraft 的微软账号"}>
        <Segmented
          value={auth}
          options={[
            ["offline", "离线"],
            ["microsoft", "微软正版"],
          ]}
          onChange={(v) => {
            setAuth(v);
            setError("");
          }}
        />
      </Field>
      {auth === "offline" ? (
        <Field label="游戏名">
          <Input autoFocus value={name} onChange={(e) => setName(e.target.value)} style={{ width: 180 }} />
        </Field>
      ) : (
        <Field label="微软账号">
          {msName ? (
            <span>
              已登录:<b>{msName}</b>
            </span>
          ) : (
            <MicrosoftLogin
              onDone={(n) => {
                setMsName(n);
                setError(existing.includes(n.toLowerCase()) ? `${n} 已经加过了` : "");
              }}
            />
          )}
        </Field>
      )}
      <Field label="登录密码" hint={auth === "offline" ? "服务器 /login 用的密码,加密存在这台设备上" : "服务器还要 /login 的才填,一般空着"}>
        <Input type="password" value={password} onChange={(e) => setPassword(e.target.value)} style={{ width: 180 }} onKeyDown={(e) => e.key === "Enter" && submit()} />
      </Field>
      <Field label="挂机方式">
        <Segmented
          value={mode}
          options={[
            ["farm", "刷怪"],
            ["fish", "钓鱼"],
            ["idle", "只挂着"],
          ]}
          onChange={setMode}
        />
      </Field>
      {error && <div style={{ color: "var(--danger)", fontSize: 12.5 }}>{error}</div>}
      <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
        <Button variant="ghost" onClick={onClose}>
          取消
        </Button>
        <Button variant="primary" onClick={submit}>
          添加
        </Button>
      </div>
    </Dialog>
  );
}
