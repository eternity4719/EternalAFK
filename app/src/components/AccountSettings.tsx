import { useState } from "react";
import { styled } from "@linaria/react";
import type { AccountConfig, FullAction, KeywordRule, Mode, TargetSort, TimedRule, WeaponKind } from "../ipc";
import { MicrosoftLogin } from "./MicrosoftLogin";
import { MobPickerField } from "./MobPicker";
import { Button, Card, CardTitle, Field, Input, NumberInput, Segmented, Select, Switch, Textarea } from "./ui";

const Grid = styled.div`
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(380px, 100%), 1fr));
  gap: 14px;
  align-items: start;
`;

const RuleRow = styled.div`
  display: grid;
  grid-template-columns: 1fr 1.6fr 72px auto;
  gap: 6px;
  align-items: start;
  margin-bottom: 6px;

  textarea {
    min-height: 30px;
    height: 30px;
  }
`;

/** 多行文本 ↔ 字符串数组(每行一个,也认逗号) */
function toLines(v: string[]): string {
  return v.join("\n");
}
function fromLines(s: string): string[] {
  return s
    .split(/[\n,，]/)
    .map((x) => x.trim())
    .filter(Boolean);
}

/** 只在失焦时提交的多行输入,打字过程中不被外部状态打断 */
function ListInput({ value, onChange, placeholder, rows = 3 }: { value: string[]; onChange: (v: string[]) => void; placeholder?: string; rows?: number }) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <Textarea
      rows={rows}
      value={draft ?? toLines(value)}
      placeholder={placeholder}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (draft !== null) onChange(fromLines(draft));
        setDraft(null);
      }}
    />
  );
}

const WEAPONS: [WeaponKind, string][] = [
  ["melee", "近战"],
  ["bow", "弓"],
  ["crossbow", "弩"],
];

const MODES: [Mode, string][] = [
  ["farm", "刷怪"],
  ["fish", "钓鱼"],
  ["idle", "只挂着"],
];

export function AccountSettings({
  account,
  defaultServer,
  onChange,
}: {
  account: AccountConfig;
  defaultServer: string;
  onChange: (a: AccountConfig) => void;
}) {
  const { combat, fishing, survival, automation } = account;
  const set = <K extends keyof AccountConfig>(k: K, v: AccountConfig[K]) => onChange({ ...account, [k]: v });
  const setCombat = (patch: Partial<typeof combat>) => set("combat", { ...combat, ...patch });
  const setFishing = (patch: Partial<typeof fishing>) => set("fishing", { ...fishing, ...patch });
  const setSurvival = (patch: Partial<typeof survival>) => set("survival", { ...survival, ...patch });
  const setAuto = (patch: Partial<typeof automation>) => set("automation", { ...automation, ...patch });
  const [showPw, setShowPw] = useState(false);

  const setKeyword = (i: number, patch: Partial<KeywordRule>) =>
    setAuto({ keyword_rules: automation.keyword_rules.map((r, k) => (k === i ? { ...r, ...patch } : r)) });
  const setTimed = (i: number, patch: Partial<TimedRule>) =>
    setAuto({ timed_rules: automation.timed_rules.map((r, k) => (k === i ? { ...r, ...patch } : r)) });

  return (
    <Grid>
      <Card>
        <CardTitle>基本</CardTitle>
        <Field label="挂机方式" hint="改了马上生效,不用重新上线">
          <Segmented value={account.mode} options={MODES} onChange={(v) => set("mode", v)} />
        </Field>
        <Field label="服务器" hint="空着就连设置里的默认服务器;不同服务器的号可以同时挂。改了下次上线生效,正挂着的不受影响">
          <Input value={account.server} placeholder={defaultServer} style={{ width: 180 }} onChange={(e) => set("server", e.target.value.trim())} />
        </Field>
        {account.auth === "microsoft" && (
          <Field label="微软正版" hint="一般不用管。很久没上线、改过微软密码,上线时提示登录过期,就在这里重新登一次">
            <MicrosoftLogin
              label="重新登录微软账号"
              onDone={(n) => {
                if (n.toLowerCase() !== account.name.toLowerCase()) throw new Error(`登的是 ${n},不是 ${account.name}。要加这个号请回列表页「添加账号」`);
              }}
            />
          </Field>
        )}
        <Field label="登录密码" hint={account.auth === "microsoft" ? "服务器还要 /login 的才填,一般空着" : "服务器的 /login 密码,加密存在这台设备上"}>
          <Input type={showPw ? "text" : "password"} value={account.password} style={{ width: 160 }} onChange={(e) => set("password", e.target.value)} />
          <Button size="small" variant="ghost" onClick={() => setShowPw(!showPw)}>
            {showPw ? "隐藏" : "显示"}
          </Button>
        </Field>
        <Field label="参与「全部上线」" hint="关掉的号只能单独点上线">
          <Switch checked={account.enabled} onChange={(v) => set("enabled", v)} />
        </Field>
      </Card>

      <Card>
        <CardTitle>刷怪</CardTitle>
        <Field label="用什么打" hint="弓、弩隔着一段距离射,练箭术、弩术;背包里要有箭,用完了会停手提示">
          <Segmented value={combat.weapon} options={WEAPONS} onChange={(v) => setCombat({ weapon: v })} />
        </Field>
        {combat.weapon === "melee" ? (
          <>
            <Field label="攻击距离余量(格)" hint="按服务器给的攻击距离(原版 3 格,修为、装备会加)少打这么多。怪在动、会被击退,不留余量反作弊会报超距离,默认 0.4">
              <NumberInput value={combat.range_margin} min={0.1} max={2} step={0.1} onChange={(v) => setCombat({ range_margin: v })} />
            </Field>
            <Field label="出手频率" hint="每下只打一只;有攻击冷却的服务器会自动等蓄力满再打(按服务器给的攻击速度算)">
              <Select value={combat.interval_ticks} onChange={(e) => setCombat({ interval_ticks: Number(e.target.value) })}>
                <option value={1}>每秒 20 下(原版连点上限)</option>
                <option value={2}>每秒 10 下</option>
                <option value={4}>每秒 5 下</option>
                <option value={10}>每秒 2 下</option>
              </Select>
            </Field>
          </>
        ) : (
          <Field label="射多远(格)" hint="太近的不射(免得被围);越远箭术、弩术经验越多,太远射不准">
            <NumberInput value={combat.ranged_min} min={2} max={60} onChange={(v) => setCombat({ ranged_min: v })} width={64} />
            到
            <NumberInput value={combat.ranged_max} min={4} max={60} onChange={(v) => setCombat({ ranged_max: v })} width={64} />
          </Field>
        )}
        <Field label="追着怪打" hint="够不着的怪走过去打,没怪了走回原地(上线时站的位置)。竞技场、副本这类怪满场跑的用;刷怪塔站桩别开">
          <Switch checked={combat.chase} onChange={(v) => setCombat({ chase: v })} />
        </Field>
        {combat.chase && (
          <Field label="追多远(格)" hint="从原地算,超出这个范围的怪不追;被传送了(进副本、回家、死了重生)以新位置为原地">
            <NumberInput value={combat.chase_radius} min={2} max={96} onChange={(v) => setCombat({ chase_radius: v })} />
          </Field>
        )}
        <Field label="打哪些生物" hint="默认所有敌对生物加僵尸猪灵;中立的、动物、玩家要打自己勾" wide>
          <MobPickerField value={combat.mobs} onChange={(v) => setCombat({ mobs: v })} />
        </Field>
        <Field label="不打起了名字的" hint="用命名牌起过名的宠物之类;有的服务器副本里的怪全带名字,别开">
          <Switch checked={combat.ignore_named} onChange={(v) => setCombat({ ignore_named: v })} />
        </Field>
        <Field label="不打驯服的">
          <Switch checked={combat.ignore_tamed} onChange={(v) => setCombat({ ignore_tamed: v })} />
        </Field>
        <Field label="不打幼年的">
          <Switch checked={combat.ignore_baby} onChange={(v) => setCombat({ ignore_baby: v })} />
        </Field>
        <Field label="先打哪只">
          <Select value={combat.sort} onChange={(e) => setCombat({ sort: e.target.value as TargetSort })}>
            <option value="angle">转头最少的</option>
            <option value="nearest">最近的</option>
            <option value="lowest_health">血最少的</option>
          </Select>
        </Field>
        <Field label="自动换武器" hint="快捷栏里挑最好的剑/斧,背包里有更好的会换上来">
          <Switch checked={combat.auto_weapon} onChange={(v) => setCombat({ auto_weapon: v })} />
        </Field>
        <Field label="武器耐久保护(%)" hint="剩余耐久低于这个就不用,免得打碎">
          <NumberInput value={combat.weapon_keep_percent} min={0} max={50} onChange={(v) => setCombat({ weapon_keep_percent: v })} />
        </Field>
      </Card>

      <Card>
        <CardTitle>钓鱼</CardTitle>
        <Field label="多久没咬钩就重抛(秒)">
          <NumberInput value={fishing.recast_secs} min={5} max={300} onChange={(v) => setFishing({ recast_secs: v })} />
        </Field>
        <Field label="鱼竿耐久保护" hint="剩余耐久低于这个就换另一根;都不够了会停下提示">
          <NumberInput value={fishing.rod_keep_durability} min={0} max={60} onChange={(v) => setFishing({ rod_keep_durability: v })} />
        </Field>
        <Field label="固定朝向" hint="不填就用进服时的朝向。在线时可以在概览页的「视角」里转好,钓鱼模式下转完自动存到这里">
          <Switch
            checked={fishing.yaw !== null}
            onChange={(v) => setFishing(v ? { yaw: 0, pitch: 30 } : { yaw: null, pitch: null })}
          />
        </Field>
        {fishing.yaw !== null && (
          <Field label="水平 / 俯仰(度)" hint="水平:0 南、90 西、180 北、-90 东;俯仰:正数往下看">
            <NumberInput value={fishing.yaw} min={-180} max={360} onChange={(v) => setFishing({ yaw: v })} width={70} />
            <NumberInput value={fishing.pitch ?? 30} min={-90} max={90} onChange={(v) => setFishing({ pitch: v })} width={70} />
          </Field>
        )}
        <Field label="背包满了">
          <Select value={fishing.when_full} onChange={(e) => setFishing({ when_full: e.target.value as FullAction })}>
            <option value="drop_junk">丢掉垃圾接着钓</option>
            <option value="command">执行一条指令</option>
            <option value="stop">停下不钓</option>
          </Select>
        </Field>
        {fishing.when_full === "drop_junk" && (
          <Field label="垃圾" hint="背包满了会丢掉的东西,每行一个物品 id" wide>
            <ListInput value={fishing.junk} onChange={(v) => setFishing({ junk: v })} />
          </Field>
        )}
        {fishing.when_full === "command" && (
          <Field label="满了执行的指令" hint="比如服务器的出售指令;一分钟最多执行一次">
            <Input value={fishing.full_command} placeholder="/sell all" style={{ width: 180 }} onChange={(e) => setFishing({ full_command: e.target.value })} />
          </Field>
        )}
      </Card>

      <Card>
        <CardTitle>生存</CardTitle>
        <Field label="自动吃东西" hint="挑背包里最顶饱的吃,吃的时候暂停刷怪和钓鱼">
          <Switch checked={survival.auto_eat} onChange={(v) => setSurvival({ auto_eat: v })} />
        </Field>
        <Field label="饱食度低于等于">
          <NumberInput value={survival.eat_food_below} min={0} max={19} onChange={(v) => setSurvival({ eat_food_below: v })} />
        </Field>
        <Field label="或者血量低于等于" hint="吃东西才能回血">
          <NumberInput value={survival.eat_health_below} min={0} max={40} onChange={(v) => setSurvival({ eat_health_below: v })} />
        </Field>
        <Field label="也当吃的" hint="物品名里带这些字的也吃,比普通食物先吃;给插件做的丹药用(比如辟谷丹),每行一个" wide>
          <ListInput value={survival.extra_foods} onChange={(v) => setSurvival({ extra_foods: v })} placeholder="辟谷丹" rows={2} />
        </Field>
        <Field label="不吃的东西" hint="每行一个物品 id" wide>
          <ListInput value={survival.food_blacklist} onChange={(v) => setSurvival({ food_blacklist: v })} rows={2} />
        </Field>
        <Field label="血量低于这个就下线保命" hint="0 = 不管;下线后不会自动连回来">
          <NumberInput value={survival.quit_health_below} min={0} max={20} onChange={(v) => setSurvival({ quit_health_below: v })} />
        </Field>
        <Field label="死了重生后执行" hint="每行一条,比如 /back" wide>
          <ListInput value={survival.respawn_commands} onChange={(v) => setSurvival({ respawn_commands: v })} placeholder="/back" rows={2} />
        </Field>
      </Card>

      <Card>
        <CardTitle>自动化</CardTitle>
        <Field label="进服后执行" hint="每行一条,进服 3 秒后发。比如 /home 刷怪点" wide>
          <ListInput value={automation.join_commands} onChange={(v) => setAuto({ join_commands: v })} placeholder="/home afk" rows={2} />
        </Field>
        <Field label="连续多少秒没打到怪就回点" hint="刷怪模式下;0 = 不管">
          <NumberInput value={automation.idle_secs} min={0} max={3600} onChange={(v) => setAuto({ idle_secs: v })} />
          <Input value={automation.idle_command} placeholder="/back" style={{ width: 120 }} onChange={(e) => setAuto({ idle_command: e.target.value })} />
        </Field>
        <Field label="聊天关键字触发" hint="聊天里出现关键字就执行指令(多条用逗号隔开);冷却秒数内不重复触发" wide>
          <div style={{ width: "100%" }}>
            {automation.keyword_rules.map((r, i) => (
              <RuleRow key={i}>
                <Input value={r.keyword} placeholder="关键字" onChange={(e) => setKeyword(i, { keyword: e.target.value })} />
                <ListInput value={r.commands} onChange={(v) => setKeyword(i, { commands: v })} placeholder="/指令" rows={1} />
                <NumberInput value={r.cooldown_secs} min={3} max={3600} onChange={(v) => setKeyword(i, { cooldown_secs: v })} width={72} />
                <Button size="small" variant="ghost" onClick={() => setAuto({ keyword_rules: automation.keyword_rules.filter((_, k) => k !== i) })}>
                  删除
                </Button>
              </RuleRow>
            ))}
            <Button size="small" onClick={() => setAuto({ keyword_rules: [...automation.keyword_rules, { keyword: "", commands: [], cooldown_secs: 30 }] })}>
              添加一条
            </Button>
          </div>
        </Field>
        <Field label="定时执行" hint="每隔几分钟执行一次" wide>
          <div style={{ width: "100%" }}>
            {automation.timed_rules.map((r, i) => (
              <RuleRow key={i} style={{ gridTemplateColumns: "84px 1fr auto" }}>
                <NumberInput value={r.every_minutes} min={1} max={1440} onChange={(v) => setTimed(i, { every_minutes: v })} />
                <ListInput value={r.commands} onChange={(v) => setTimed(i, { commands: v })} placeholder="/指令" rows={1} />
                <Button size="small" variant="ghost" onClick={() => setAuto({ timed_rules: automation.timed_rules.filter((_, k) => k !== i) })}>
                  删除
                </Button>
              </RuleRow>
            ))}
            <Button size="small" onClick={() => setAuto({ timed_rules: [...automation.timed_rules, { every_minutes: 30, commands: [] }] })}>
              添加一条
            </Button>
          </div>
        </Field>
      </Card>
    </Grid>
  );
}
