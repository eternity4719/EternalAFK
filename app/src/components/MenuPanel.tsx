import { useState } from "react";
import { styled } from "@linaria/react";
import { api, IS_ANDROID, type MenuView, type SlotView } from "../ipc";
import { itemName } from "../lib/items";
import { McText } from "./ChatPanel";
import { SlotCell } from "./Inventory";
import { ItemIcon } from "./ItemIcon";
import { Button, Card, CardTitle } from "./ui";

const Body = styled.div`
  display: flex;
  gap: 18px;
  align-items: flex-start;
  flex-wrap: wrap;

  .grid {
    display: grid;
    gap: 4px;
  }

  .caption {
    margin: 10px 0 4px;
    font-size: 11.5px;
    color: var(--text-3);
  }

  .caption:first-child {
    margin-top: 0;
  }

  .info {
    flex: 1;
    min-width: 220px;
    max-width: 360px;
    padding: 10px 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-l);
    background: rgba(12, 6, 22, 0.88);
    font-size: 12.5px;
    line-height: 1.6;
  }

  .info .name {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    font-weight: 600;
  }

  .info .lore {
    margin-top: 4px;
    color: #a8a8c8;
  }

  .info .hint {
    color: var(--text-3);
  }

  .carried {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
    color: var(--gold);
  }
`;

function nameOf(s: SlotView) {
  return s.name_spans?.length ? <McText spans={s.name_spans} /> : s.name || itemName(s.id);
}

/** 物品详情:名字(带颜色)、数量、说明,和游戏里鼠标指着物品看到的差不多 */
function ItemInfo({ slot }: { slot: SlotView }) {
  return (
    <>
      <div className="name">
        <ItemIcon id={slot.id} size={28} />
        <span>{nameOf(slot)}</span>
        {slot.count > 1 && <span className="hint">×{slot.count}</span>}
      </div>
      {slot.lore?.map((line, i) => (
        <div className="lore" key={i}>
          {line.length ? <McText spans={line} /> : " "}
        </div>
      ))}
    </>
  );
}

/**
 * 服务器给号打开的界面(箱子、插件做的菜单):和游戏里一样点。
 * 左键拿起/放下,右键拿一半/放一个,按住 Shift 点是整组快速移到另一边。
 */
export function MenuPanel({ name, menu }: { name: string; menu: MenuView }) {
  const [hover, setHover] = useState<number | null>(null);
  const click = (slot: number, button: "left" | "right" | "shift") => api.menuClick(name, menu.id, slot, button);
  const cell = (i: number) => (
    <SlotCell
      key={i}
      index={i}
      slot={menu.slots[i]}
      onClick={(n, e) => click(n, e.shiftKey ? "shift" : "left")}
      onRightClick={(n) => click(n, "right")}
      onHover={setHover}
    />
  );
  const range = (from: number, to: number) => Array.from({ length: Math.max(0, to - from) }, (_, k) => from + k);
  const main = menu.player_start;
  const hovered = hover !== null ? menu.slots[hover] : undefined;

  return (
    <Card>
      <CardTitle
        aside={
          <Button size="small" onClick={() => api.menuClose(name)}>
            关闭界面
          </Button>
        }
      >
        {menu.title.length ? <McText spans={menu.title} /> : "服务器打开的界面"}
      </CardTitle>
      <Body>
        <div>
          <div className="grid" style={{ gridTemplateColumns: `repeat(${menu.cols}, minmax(0, 42px))` }}>
            {range(0, main).map(cell)}
          </div>
          <p className="caption">自己的背包</p>
          <div className="grid" style={{ gridTemplateColumns: "repeat(9, minmax(0, 42px))" }}>
            {range(main, main + 27).map(cell)}
          </div>
          <p className="caption">快捷栏</p>
          <div className="grid" style={{ gridTemplateColumns: "repeat(9, minmax(0, 42px))" }}>
            {range(main + 27, main + 36).map(cell)}
          </div>
        </div>
        <div className="info">
          {hovered?.id ? <ItemInfo slot={hovered} /> : <span className="hint">{IS_ANDROID ? "点一下格子 = 左键点,长按 = 右键点;点过的格子这里显示物品说明。" : "鼠标指着格子看物品说明。左键点、右键点、按住 Shift 点,和游戏里一样。"}</span>}
          {menu.carried.id && (
            <div className="carried">
              <span>手上拿着</span>
              <ItemIcon id={menu.carried.id} size={24} />
              <span>
                {nameOf(menu.carried)}
                {menu.carried.count > 1 && ` ×${menu.carried.count}`}
              </span>
            </div>
          )}
        </div>
      </Body>
    </Card>
  );
}
