import { useState } from "react";
import { styled } from "@linaria/react";
import { api } from "../ipc";
import { entityName } from "../lib/items";
import { KNOWN_MOBS, MOB_GROUPS } from "../lib/mobs";
import { MobIcon } from "./ItemIcon";
import { Button, CardTitle, Dialog, Input } from "./ui";

const Summary = styled.div`
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;

  .icons {
    display: flex;
    gap: 2px;
  }

  .count {
    font-size: 12.5px;
    color: var(--text-2);
  }
`;

const Body = styled.div`
  flex: 1;
  min-height: 0;
  overflow: auto;
  margin: 0 -4px;
  padding: 0 4px;

  section + section {
    margin-top: 16px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }

  header h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }

  header small {
    font-size: 12px;
    color: var(--text-3);
  }

  header .grow {
    flex: 1;
  }

  .hint {
    margin: -4px 0 8px;
    font-size: 12px;
    color: var(--text-3);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 6px;
  }

  .mob {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: rgba(7, 12, 18, 0.45);
    color: var(--text-2);
    font: inherit;
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
    opacity: 0.6;
    transition:
      opacity 120ms,
      border-color 120ms,
      background 120ms;
  }

  .mob:hover {
    opacity: 0.9;
  }

  .mob[aria-pressed="true"] {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--text);
    opacity: 1;
  }

  .mob span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .add {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
`;

const Footer = styled.div`
  display: flex;
  justify-content: space-between;
  gap: 8px;
  padding-top: 12px;
`;

/** 设置里的「打哪些生物」:显示选了哪些,点按钮弹窗勾选 */
export function MobPickerField({ value, onChange }: { value: string[]; onChange: (v: string[]) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <Summary>
      <span className="icons">
        {value.slice(0, 10).map((id) => (
          <MobIcon key={id} id={id} size={20} title={entityName(id)} />
        ))}
      </span>
      <span className="count">{value.length ? `共 ${value.length} 种` : "一种都没选,不会打任何东西"}</span>
      <Button size="small" onClick={() => setOpen(true)}>
        选择
      </Button>
      {open && <MobPicker value={value} onChange={onChange} onClose={() => setOpen(false)} />}
    </Summary>
  );
}

function MobPicker({ value, onChange, onClose }: { value: string[]; onChange: (v: string[]) => void; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [custom, setCustom] = useState("");
  const selected = new Set(value);
  const q = query.trim().toLowerCase();
  const match = (id: string) => !q || id.includes(q) || entityName(id).includes(q);
  // 目录里没有的(模组、插件加的实体),单独列在「其他」里
  const others = value.filter((id) => !KNOWN_MOBS.has(id));

  const toggle = (id: string) => onChange(selected.has(id) ? value.filter((v) => v !== id) : [...value, id]);
  const setGroup = (ids: string[], on: boolean) => {
    const rest = value.filter((v) => !ids.includes(v));
    onChange(on ? [...rest, ...ids] : rest);
  };
  const addCustom = () => {
    const id = custom.trim().toLowerCase().replace(/^minecraft:/, "");
    if (id && !selected.has(id)) onChange([...value, id]);
    setCustom("");
  };
  const restore = async () => onChange((await api.defaultAccount()).combat.mobs);

  const tile = (id: string) => (
    <button key={id} type="button" className="mob" aria-pressed={selected.has(id)} onClick={() => toggle(id)} title={id}>
      <MobIcon id={id} size={22} />
      <span>{entityName(id)}</span>
    </button>
  );

  return (
    <Dialog wide onClose={onClose}>
      <CardTitle aside={<Input placeholder="搜索名字或 id" value={query} onChange={(e) => setQuery(e.target.value)} style={{ width: 180 }} />}>
        打哪些生物
      </CardTitle>
      <Body>
        {MOB_GROUPS.map((g) => {
          const ids = g.ids.filter(match);
          if (!ids.length) return null;
          const picked = g.ids.filter((id) => selected.has(id)).length;
          return (
            <section key={g.key}>
              <header>
                <h3>{g.title}</h3>
                <small>
                  已选 {picked} / {g.ids.length}
                </small>
                <span className="grow" />
                <Button size="small" variant="ghost" onClick={() => setGroup(g.ids, true)}>
                  全选
                </Button>
                <Button size="small" variant="ghost" onClick={() => setGroup(g.ids, false)}>
                  全不选
                </Button>
              </header>
              {g.hint && <div className="hint">{g.hint}</div>}
              <div className="grid">{ids.map(tile)}</div>
            </section>
          );
        })}
        <section>
          <header>
            <h3>其他</h3>
            <small>上面没有的实体(模组、插件加的),填实体 id</small>
          </header>
          {others.length > 0 && <div className="grid">{others.filter(match).map(tile)}</div>}
          <div className="add">
            <Input
              placeholder="比如 minecraft:zombie"
              value={custom}
              onChange={(e) => setCustom(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && addCustom()}
              style={{ width: 220 }}
            />
            <Button size="small" onClick={addCustom}>
              添加
            </Button>
          </div>
        </section>
      </Body>
      <Footer>
        <Button variant="ghost" onClick={restore}>
          恢复默认
        </Button>
        <Button variant="primary" onClick={onClose}>
          完成
        </Button>
      </Footer>
    </Dialog>
  );
}
