import { useState } from "react";
import { styled } from "@linaria/react";
import { api, type AccountStats } from "../ipc";
import { usePoll } from "../hooks";
import { StatsTables } from "../components/StatsTables";
import { Select } from "../components/ui";

const Bar = styled.div`
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
  font-size: 13px;
  color: var(--text-2);
`;

/** 把几个号的统计加在一起 */
function merge(all: AccountStats[]): AccountStats {
  const out: AccountStats = { kills: {}, catches: {}, gained: {}, online_secs: 0, attacks: 0, casts: 0, daily: {} };
  const add = (into: Record<string, number>, from: Record<string, number>) => {
    for (const [k, v] of Object.entries(from)) into[k] = (into[k] ?? 0) + v;
  };
  for (const s of all) {
    add(out.kills, s.kills);
    add(out.catches, s.catches);
    add(out.gained, s.gained);
    out.online_secs += s.online_secs;
    out.attacks += s.attacks;
    out.casts += s.casts;
    for (const [day, d] of Object.entries(s.daily)) {
      const t = (out.daily[day] ??= { kills: 0, catches: 0, gained: 0, online_secs: 0 });
      t.kills += d.kills;
      t.catches += d.catches;
      t.gained += d.gained;
      t.online_secs += d.online_secs;
    }
  }
  return out;
}

export function StatsPage({ names }: { names: string[] }) {
  const stats = usePoll<Record<string, AccountStats>>(() => api.stats(), 4000);
  const [who, setWho] = useState("__all");
  const picked = stats ? (who === "__all" ? merge(Object.values(stats)) : stats[who]) : undefined;
  return (
    <div>
      <Bar>
        看哪个号:
        <Select value={who} onChange={(e) => setWho(e.target.value)}>
          <option value="__all">所有号合计</option>
          {names.map((n) => (
            <option key={n} value={n.toLowerCase()}>
              {n}
            </option>
          ))}
        </Select>
        <span>统计存在本机,程序关了也不丢</span>
      </Bar>
      <StatsTables stats={picked} />
    </div>
  );
}
