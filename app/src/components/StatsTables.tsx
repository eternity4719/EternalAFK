import { styled } from "@linaria/react";
import type { AccountStats } from "../ipc";
import { duration, num, sortedEntries, sumValues } from "../lib/format";
import { entityName, itemName } from "../lib/items";
import { ItemIcon, MobIcon } from "./ItemIcon";
import { Card, CardTitle, Empty, StatGrid } from "./ui";

const Tables = styled.div`
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
  gap: 14px;
  align-items: start;
`;

const List = styled.ul`
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: 360px;
  overflow: auto;

  li {
    display: grid;
    grid-template-columns: 24px 1fr auto;
    align-items: center;
    gap: 8px;
    padding: 5px 2px;
    border-bottom: 1px solid rgba(78, 130, 150, 0.1);
    font-size: 13px;
  }

  /* 中文字在行里偏下,图标按格子居中会显得高一点(实测高 1 像素),往下挪 1 像素对齐 */
  li > i {
    position: relative;
    top: 1px;
  }

  li b {
    font-family: var(--mono);
    font-weight: 500;
    color: var(--text-2);
  }

  li .bar {
    grid-column: 2 / 4;
    height: 3px;
    border-radius: 2px;
    background: var(--accent-soft);
  }

  li .bar i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
  }
`;

const Days = styled.div`
  display: flex;
  align-items: flex-end;
  gap: 4px;
  height: 110px;
  padding-top: 8px;

  .day {
    flex: 1;
    max-width: 44px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    height: 100%;
    justify-content: flex-end;
    font-size: 10.5px;
    color: var(--text-3);
  }

  .bars {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    width: 100%;
    flex: 1;
  }

  .bars i {
    flex: 1;
    min-height: 1px;
    border-radius: 2px 2px 0 0;
  }
`;

function EntryList({ rec, kind }: { rec: Record<string, number> | undefined; kind: "mob" | "item" }) {
  const entries = sortedEntries(rec);
  if (!entries.length) return <Empty>还没有</Empty>;
  const top = entries[0][1];
  return (
    <List>
      {entries.map(([id, n]) => {
        return (
          <li key={id}>
            {kind === "mob" ? <MobIcon id={id} size={22} /> : <ItemIcon id={id} size={22} />}
            <span>{kind === "mob" ? entityName(id) : itemName(id)}</span>
            <b>{num(n)}</b>
            <span className="bar">
              <i style={{ width: `${(n / top) * 100}%` }} />
            </span>
          </li>
        );
      })}
    </List>
  );
}

export function StatsTables({ stats }: { stats: AccountStats | undefined }) {
  const s = stats;
  const days = s
    ? Object.entries(s.daily)
        .sort((a, b) => a[0].localeCompare(b[0]))
        .slice(-14)
    : [];
  const peak = Math.max(1, ...days.map(([, d]) => Math.max(d.kills, d.catches)));
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <Card>
        <CardTitle>累计</CardTitle>
        <StatGrid>
          <div>
            <span>击杀</span>
            <b>{num(sumValues(s?.kills))}</b>
          </div>
          <div>
            <span>出手</span>
            <b>{num(s?.attacks ?? 0)}</b>
          </div>
          <div>
            <span>渔获</span>
            <b>{num(sumValues(s?.catches))}</b>
          </div>
          <div>
            <span>抛竿</span>
            <b>{num(s?.casts ?? 0)}</b>
          </div>
          <div>
            <span>捡到的东西</span>
            <b>{num(sumValues(s?.gained))}</b>
          </div>
          <div>
            <span>挂机时长</span>
            <b style={{ fontSize: 15 }}>{duration(s?.online_secs ?? 0)}</b>
          </div>
        </StatGrid>
        {days.length > 0 && (
          <>
            <Days>
              {days.map(([date, d]) => (
                <div className="day" key={date} title={`${date}:击杀 ${d.kills},渔获 ${d.catches},挂机 ${duration(d.online_secs)}`}>
                  <div className="bars">
                    <i style={{ height: `${(d.kills / peak) * 100}%`, background: "#f87171" }} />
                    <i style={{ height: `${(d.catches / peak) * 100}%`, background: "#38bdf8" }} />
                  </div>
                  {date.slice(5)}
                </div>
              ))}
            </Days>
            <div style={{ fontSize: 12, color: "var(--text-3)" }}>最近 14 天:红色是击杀,蓝色是渔获</div>
          </>
        )}
      </Card>
      <Tables>
        <Card>
          <CardTitle>击杀</CardTitle>
          <EntryList rec={s?.kills} kind="mob" />
        </Card>
        <Card>
          <CardTitle>渔获</CardTitle>
          <EntryList rec={s?.catches} kind="item" />
        </Card>
        <Card>
          <CardTitle>捡到的东西</CardTitle>
          <EntryList rec={s?.gained} kind="item" />
        </Card>
      </Tables>
    </div>
  );
}
