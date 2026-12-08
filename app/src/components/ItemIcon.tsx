import { styled } from "@linaria/react";
import { ATLAS_CELL, ATLAS_COLS, ATLAS_ROWS, ATLAS_URL, HEADS, headIndexOf, iconIndex, itemName } from "../lib/items";

const Icon = styled.i`
  display: inline-block;
  flex: none;
  background-repeat: no-repeat;
  vertical-align: middle;
`;

type Atlas = { url: string; cols: number; rows: number; cell: number };

const ITEMS: Atlas = { url: ATLAS_URL, cols: ATLAS_COLS, rows: ATLAS_ROWS, cell: ATLAS_CELL };

/** 从图集里按格位取一格;size 不是格子的整数倍时浏览器会平滑缩放,列表里的小图标够用 */
function Sprite({ atlas, index, size, title }: { atlas: Atlas; index: number; size: number; title?: string }) {
  if (index < 0) {
    return <Icon style={{ width: size, height: size }} title={title} />;
  }
  const scale = size / atlas.cell;
  const col = index % atlas.cols;
  const row = Math.floor(index / atlas.cols);
  return (
    <Icon
      title={title}
      style={{
        width: size,
        height: size,
        backgroundImage: `url(${atlas.url})`,
        backgroundSize: `${atlas.cols * atlas.cell * scale}px ${atlas.rows * atlas.cell * scale}px`,
        backgroundPosition: `-${col * size}px -${row * size}px`,
        imageRendering: scale >= 1 ? "pixelated" : "auto",
      }}
    />
  );
}

/** 物品图标 */
export function ItemIcon({ id, size = 32, title }: { id: string; size?: number; title?: string }) {
  const i = iconIndex(id);
  return <Sprite atlas={ITEMS} index={i} size={size} title={i < 0 ? (title ?? itemName(id)) : title} />;
}

/** 没有头像也没有刷怪蛋的生物,拿相近的物品当图标 */
const MOB_ITEM_ICON: Record<string, string> = {
  player: "player_head",
  mannequin: "player_head",
  ender_dragon: "dragon_head",
};

/** 生物图标:有头像用头像(像物品栏里的僵尸头),没有的退回刷怪蛋 */
export function MobIcon({ id, size = 32, title }: { id: string; size?: number; title?: string }) {
  const head = headIndexOf(id);
  if (head >= 0) {
    return <Sprite atlas={HEADS} index={head} size={size} title={title} />;
  }
  const item = MOB_ITEM_ICON[id] ?? `${id}_spawn_egg`;
  return <ItemIcon id={item} size={size} title={title} />;
}
