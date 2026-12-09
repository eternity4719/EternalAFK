import { useEffect, useState } from "react";
import { styled } from "@linaria/react";
import { api, type AccountConfig, type AccountStats, type BotView, type MapView as MapData } from "../ipc";
import { usePoll } from "../hooks";
import { direction, duration, num, worldName } from "../lib/format";
import { itemName } from "../lib/items";
import { AccountSettings } from "../components/AccountSettings";
import { ChatPanel } from "../components/ChatPanel";
import { Inventory } from "../components/Inventory";
import { MenuPanel } from "../components/MenuPanel";
import { ItemIcon } from "../components/ItemIcon";
import { LookControl, yawToward } from "../components/LookControl";
import { MapView } from "../components/MapView";
import { StatsTables } from "../components/StatsTables";
import { Button, Card, CardTitle, Empty, Meter, Segmented, StatGrid, Tag } from "../components/ui";

type Tab = "overview" | "inventory" | "map" | "chat" | "settings" | "stats";

const Page = styled.div`
  display: flex;
  flex-direction: column;
  gap: 14px;
`;

const Header = styled.div`
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;

  h1 {
    margin: 0;
    font-size: 19px;
    font-weight: 700;
  }

  .status {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
`;

const Two = styled.div`
  display: grid;
  grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
  gap: 14px;
  align-items: start;

  @media (max-width: 1080px) {
    grid-template-columns: minmax(0, 1fr);
  }
`;

const STATUS_LABEL: Record<string, string> = { offline: "离线", connecting: "连接中", online: "在线", reconnecting: "等待重连" };

export function AccountPage({
  name,
  view,
  account,
  defaultServer,
  onBack,
  onChange,
  onDelete,
}: {
  name: string;
  view: BotView | undefined;
  account: AccountConfig;
  defaultServer: string;
  onBack: () => void;
  onChange: (a: AccountConfig) => void;
  onDelete: () => void;
}) {
  const [tab, setTab] = useState<Tab>("overview");
  const online = view?.status === "online";
  const busy = view && view.status !== "offline";
  /** 转视角。钓鱼模式改「固定朝向」的设置(钓鱼时一直按它摆头,直接转会被摆回去),别的模式直接转 */
  const turn = (yaw: number, pitch: number) => {
    if (account.mode === "fish") onChange({ ...account, fishing: { ...account.fishing, yaw, pitch } });
    else void api.look(name, yaw, pitch);
  };

  return (
    <Page>
      <Header>
        <Button variant="ghost" onClick={onBack}>
          ← 返回
        </Button>
        <h1>{name}</h1>
        <Tag data-tone={online ? "success" : busy ? "gold" : undefined}>{STATUS_LABEL[view?.status ?? "offline"]}</Tag>
        <span className="status">{online ? view?.activity : view?.status_text}</span>
        <Segmented
          value={tab}
          options={[
            ["overview", "概览"],
            ["inventory", "背包"],
            ["map", "地形图"],
            ["chat", "聊天"],
            ["settings", "设置"],
            ["stats", "统计"],
          ]}
          onChange={setTab}
        />
        <Button variant={busy ? undefined : "primary"} onClick={() => (busy ? api.stop(name) : api.start(name))}>
          {busy ? "下线" : "上线"}
        </Button>
      </Header>

      {/* 服务器给号打开了界面(箱子、菜单):不管在哪个页签都顶在最上面,点完关掉就没了 */}
      {online && view?.menu && <MenuPanel name={name} menu={view.menu} />}

      {tab === "overview" && <Overview name={name} view={view} account={account} turn={turn} onTab={setTab} />}
      {tab === "inventory" &&
        (online && view ? (
          <Card>
            <CardTitle>背包</CardTitle>
            <Inventory slots={view.inventory} held={view.held_slot} onDrop={(s) => api.dropSlot(name, s)} onSelect={(s) => api.selectSlot(name, s)} />
          </Card>
        ) : (
          <Empty>上线后才能看背包</Empty>
        ))}
      {tab === "map" && (online && view ? <MapTab name={name} view={view} turn={turn} /> : <Empty>上线后才能看周围地形</Empty>)}
      {tab === "chat" && (
        <Card>
          <CardTitle>聊天和记录</CardTitle>
          <ChatPanel name={name} online={online} />
        </Card>
      )}
      {tab === "settings" && (
        <>
          <AccountSettings account={account} defaultServer={defaultServer} onChange={onChange} />
          <Card>
            <CardTitle>删除这个号</CardTitle>
            <div style={{ display: "flex", alignItems: "center", gap: 12, fontSize: 13, color: "var(--text-2)" }}>
              <span style={{ flex: 1 }}>只是从挂机程序里删掉,游戏里的号不受影响。统计数据保留,再加回来还在。</span>
              <DeleteButton onDelete={onDelete} />
            </div>
          </Card>
        </>
      )}
      {tab === "stats" && <StatsTab name={name} />}
    </Page>
  );
}

function DeleteButton({ onDelete }: { onDelete: () => void }) {
  const [sure, setSure] = useState(false);
  useEffect(() => {
    if (!sure) return;
    const t = window.setTimeout(() => setSure(false), 4000);
    return () => window.clearTimeout(t);
  }, [sure]);
  return (
    <Button variant="danger" onClick={() => (sure ? onDelete() : setSure(true))}>
      {sure ? "再点一次确认删除" : "删除"}
    </Button>
  );
}

function Overview({
  name,
  view,
  account,
  turn,
  onTab,
}: {
  name: string;
  view: BotView | undefined;
  account: AccountConfig;
  turn: (yaw: number, pitch: number) => void;
  onTab: (t: Tab) => void;
}) {
  const combat = account.combat;
  if (!view || view.status !== "online") {
    return (
      <Two>
        <Card>
          <CardTitle>状态</CardTitle>
          <Empty>{view?.status_text || "还没上线。点右上角「上线」开始挂机。"}</Empty>
        </Card>
        <Card>
          <CardTitle>最近的记录</CardTitle>
          <ChatPanel name={name} online={false} />
        </Card>
      </Two>
    );
  }
  const held = view.inventory[36 + view.held_slot];
  return (
    <Two>
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <Card>
          <CardTitle>状态</CardTitle>
          <Meter name="血量" value={view.health} max={view.max_health || 20} color="#f87171" text={`${view.health.toFixed(1)} / ${(view.max_health || 20).toFixed(0)}`} />
          <Meter name="饱食" value={view.food} max={20} color="#fbbf24" text={`${view.food} / 20`} />
          <Meter name="经验" value={view.xp_progress} max={1} color="#a3e635" text={`${view.xp_level} 级`} />
          <StatGrid>
            <div>
              <span>击杀</span>
              <b>{num(view.kills)}</b>
            </div>
            <div>
              <span>每分钟击杀</span>
              <b>{num(view.kills_per_min)}</b>
            </div>
            <div>
              <span>渔获</span>
              <b>{num(view.catches)}</b>
            </div>
            <div>
              <span>附近的怪</span>
              <b>{view.mobs_near}</b>
            </div>
            <div>
              <span>这次在线</span>
              <b style={{ fontSize: 14 }}>{duration(view.online_secs)}</b>
            </div>
            <div>
              <span>延迟 / TPS</span>
              <b style={{ fontSize: 14 }}>
                {view.ping}ms<small>{view.tps ? view.tps.toFixed(1) : "—"}</small>
              </b>
            </div>
          </StatGrid>
          <div style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 13, color: "var(--text-2)" }}>
            {held && held.id ? (
              <>
                <ItemIcon id={held.id} size={24} />
                手上:{held.name || itemName(held.id)}
                {held.max_durability > 0 && <Tag>耐久 {held.durability}/{held.max_durability}</Tag>}
              </>
            ) : (
              "手上空着"
            )}
            {combat.weapon === "melee" ? (
              <Tag title="服务器给的攻击距离减去设置里的余量">攻击距离 {view.attack_range.toFixed(1)} 格</Tag>
            ) : (
              <Tag>
                射程 {Math.min(combat.ranged_min, combat.ranged_max)}~{Math.max(combat.ranged_min, combat.ranged_max)} 格
              </Tag>
            )}
            <span style={{ flex: 1 }} />
            <span>
              {worldName(view.world)} · {view.pos?.map(Math.floor).join(", ")}
            </span>
          </div>
          {view.warnings.map((w) => (
            <div key={w} style={{ color: "var(--warn)", fontSize: 12.5 }}>
              ⚠ {w}
            </div>
          ))}
        </Card>
        <Card>
          <CardTitle aside={<Button size="small" variant="ghost" onClick={() => onTab("map")}>看地形图</Button>}>附近的玩家</CardTitle>
          {view.players_near.length ? (
            view.players_near.map((p) => (
              <div key={p.name} style={{ display: "flex", justifyContent: "space-between", fontSize: 13 }}>
                <span>{p.name}</span>
                <span style={{ color: "var(--text-2)" }}>
                  {Math.round(p.distance)} 格 · {direction(p.bearing)}边
                </span>
              </div>
            ))
          ) : (
            <Empty style={{ padding: 10 }}>附近没人</Empty>
          )}
        </Card>
        <LookControl view={view} mode={account.mode} turn={turn} />
      </div>
      <Card>
        <CardTitle aside={<Button size="small" variant="ghost" onClick={() => onTab("chat")}>发消息</Button>}>最近的记录</CardTitle>
        <ChatPanel name={name} online />
      </Card>
    </Two>
  );
}

function MapTab({ name, view, turn }: { name: string; view: BotView; turn: (yaw: number, pitch: number) => void }) {
  const map = usePoll<MapData | null>(() => api.map(name), 2000, [name]);
  useEffect(() => () => void api.stopMap(), []);
  return (
    <Card>
      <CardTitle aside={<span style={{ fontSize: 12.5, color: "var(--text-3)" }}>点图上一处,号就转身朝那边</span>}>周围地形</CardTitle>
      {map ? <MapView map={map} onPick={(dx, dz) => turn(Math.round(yawToward(dx, dz) * 10) / 10, view.pitch)} /> : <Empty>正在画图……(两秒左右)</Empty>}
    </Card>
  );
}

function StatsTab({ name }: { name: string }) {
  const stats = usePoll<Record<string, AccountStats>>(() => api.stats(), 4000);
  const mine = stats?.[name.toLowerCase()];
  return (
    <>
      <StatsTables stats={mine} />
      <div style={{ display: "flex", justifyContent: "flex-end" }}>
        <Button size="small" variant="ghost" onClick={() => api.resetStats(name)}>
          清空这个号的统计
        </Button>
      </div>
    </>
  );
}
