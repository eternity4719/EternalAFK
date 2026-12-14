import { useState } from "react";
import { styled } from "@linaria/react";
import type { SlotView } from "../ipc";
import { itemName } from "../lib/items";
import { ItemIcon } from "./ItemIcon";
import { Button } from "./ui";

// 原版玩家背包的格子编号
const ARMOR = [5, 6, 7, 8];
const MAIN = Array.from({ length: 27 }, (_, i) => 9 + i);
const HOTBAR = Array.from({ length: 9 }, (_, i) => 36 + i);
const OFFHAND = 45;
const ARMOR_NAMES = ["头盔", "胸甲", "护腿", "靴子"];

const Wrap = styled.div`
  display: flex;
  gap: 18px;
  align-items: flex-start;
  flex-wrap: wrap;

  .col {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .grid {
    display: grid;
    /* 手机上一行九格放不下 42px,格子跟着缩 */
    grid-template-columns: repeat(9, minmax(0, 42px));
    gap: 4px;
  }

  .hotbar {
    margin-top: 10px;
  }

  .caption {
    margin: 0 0 4px;
    font-size: 11.5px;
    color: var(--text-3);
  }
`;

const Slot = styled.button`
  position: relative;
  width: 100%;
  max-width: 42px;
  aspect-ratio: 1;
  padding: 0;
  border: 1px solid rgba(78, 130, 150, 0.2);
  border-radius: var(--radius);
  background: rgba(5, 9, 14, 0.75);
  box-shadow: var(--well-shadow);
  display: grid;
  place-items: center;
  cursor: pointer;

  &:hover {
    border-color: var(--border-hover);
    background: rgba(25, 40, 55, 0.8);
  }

  &[data-held] {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent), 0 0 12px -2px rgba(45, 212, 191, 0.6);
  }

  &[data-open] {
    border-color: var(--gold);
  }

  .count {
    position: absolute;
    right: 3px;
    bottom: 1px;
    font-size: 11px;
    font-weight: 700;
    color: #fff;
    text-shadow: 1px 1px 0 #2a2a2a;
    pointer-events: none;
  }

  .dur {
    position: absolute;
    left: 5px;
    right: 5px;
    bottom: 3px;
    height: 2px;
    background: #111;
    pointer-events: none;
  }

  .dur i {
    display: block;
    height: 100%;
  }

  .enchanted {
    position: absolute;
    inset: 4px;
    border-radius: 2px;
    background: linear-gradient(135deg, rgba(190, 120, 255, 0.28), transparent 60%);
    pointer-events: none;
  }

  .placeholder {
    font-size: 10px;
    color: var(--text-3);
  }
`;

const Popover = styled.div`
  margin-top: 12px;
  padding: 10px 12px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-l);
  background: var(--surface-2);
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;

  .info {
    flex: 1;
    min-width: 160px;
    font-size: 12.5px;
  }

  .info b {
    font-size: 13.5px;
  }

  .info span {
    display: block;
    color: var(--text-3);
  }
`;

function durColor(left: number, max: number) {
  const r = left / max;
  return r > 0.5 ? "#4ade80" : r > 0.2 ? "#fbbf24" : "#f87171";
}

/** 一个物品格。背包和服务器界面共用;界面那边要分左右键、Shift,还要知道鼠标指着哪格 */
export function SlotCell({
  slot,
  index,
  held = false,
  open = false,
  onClick,
  onRightClick,
  onHover,
  placeholder,
}: {
  slot?: SlotView;
  index: number;
  held?: boolean;
  open?: boolean;
  onClick: (i: number, e: React.MouseEvent) => void;
  onRightClick?: (i: number) => void;
  onHover?: (i: number | null) => void;
  placeholder?: string;
}) {
  const empty = !slot || !slot.id;
  // 界面里鼠标悬停有详细说明,不用浏览器自带的提示
  const title = empty || onHover ? undefined : `${slot.name || itemName(slot.id)}${slot.count > 1 ? ` ×${slot.count}` : ""}`;
  return (
    <Slot
      type="button"
      data-held={held ? "" : undefined}
      data-open={open ? "" : undefined}
      title={title}
      onClick={(e) => onClick(index, e)}
      onContextMenu={(e) => {
        if (!onRightClick) return;
        e.preventDefault();
        onRightClick(index);
      }}
      onMouseEnter={() => onHover?.(index)}
      onMouseLeave={() => onHover?.(null)}
    >
      {empty ? (
        placeholder && <span className="placeholder">{placeholder}</span>
      ) : (
        <>
          <ItemIcon id={slot.id} size={32} />
          {slot.enchanted && <span className="enchanted" />}
          {slot.count > 1 && <span className="count">{slot.count}</span>}
          {slot.max_durability > 0 && slot.durability < slot.max_durability && (
            <span className="dur">
              <i style={{ width: `${(slot.durability / slot.max_durability) * 100}%`, background: durColor(slot.durability, slot.max_durability) }} />
            </span>
          )}
        </>
      )}
    </Slot>
  );
}

export function Inventory({ slots, held, onDrop, onSelect }: { slots: SlotView[]; held: number; onDrop: (slot: number) => void; onSelect: (hotbar: number) => void }) {
  const [open, setOpen] = useState<number | null>(null);
  const heldIndex = 36 + held;
  const cell = (i: number, placeholder?: string) => (
    <SlotCell key={i} slot={slots[i]} index={i} held={i === heldIndex} open={i === open} placeholder={placeholder} onClick={(n) => setOpen(open === n ? null : n)} />
  );
  const sel = open !== null ? slots[open] : undefined;
  return (
    <div>
      <Wrap>
        <div className="col">
          <p className="caption">盔甲</p>
          {ARMOR.map((i, k) => cell(i, ARMOR_NAMES[k]))}
          <p className="caption" style={{ marginTop: 8 }}>
            副手
          </p>
          {cell(OFFHAND, "副手")}
        </div>
        <div>
          <p className="caption">背包</p>
          <div className="grid">{MAIN.map((i) => cell(i))}</div>
          <p className="caption hotbar">快捷栏(亮框是手上拿的)</p>
          <div className="grid">{HOTBAR.map((i) => cell(i))}</div>
        </div>
      </Wrap>
      {open !== null && (
        <Popover>
          {sel && sel.id ? (
            <>
              <ItemIcon id={sel.id} size={32} />
              <div className="info">
                <b>{sel.name || itemName(sel.id)}</b>
                <span>
                  {sel.id} · {sel.count} 个
                  {sel.max_durability > 0 && ` · 耐久 ${sel.durability}/${sel.max_durability}`}
                  {sel.enchanted && " · 带附魔"}
                </span>
              </div>
              {open >= 36 && open <= 44 && open !== heldIndex && (
                <Button size="small" onClick={() => onSelect(open - 36)}>
                  拿到手上
                </Button>
              )}
              <Button
                size="small"
                variant="danger"
                onClick={() => {
                  onDrop(open);
                  setOpen(null);
                }}
              >
                丢掉这一组
              </Button>
            </>
          ) : (
            <>
              <div className="info">
                <span>空格子</span>
              </div>
              {open >= 36 && open <= 44 && open !== heldIndex && (
                <Button size="small" onClick={() => onSelect(open - 36)}>
                  切到这一格(空手)
                </Button>
              )}
            </>
          )}
          <Button size="small" variant="ghost" onClick={() => setOpen(null)}>
            关闭
          </Button>
        </Popover>
      )}
    </div>
  );
}
