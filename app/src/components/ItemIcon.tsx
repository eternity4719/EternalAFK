import { styled } from "@linaria/react";
import { ATLAS_CELL, ATLAS_COLS, ATLAS_ROWS, ATLAS_URL, iconIndex, itemName } from "../lib/items";

const Icon = styled.i`
  display: inline-block;
  flex: none;
  background-repeat: no-repeat;
  vertical-align: middle;
`;

/** 物品图标:图集里按格位取;size 不是 32 的整数倍时浏览器会平滑缩放,列表里的小图标够用 */
export function ItemIcon({ id, size = 32, title }: { id: string; size?: number; title?: string }) {
  const i = iconIndex(id);
  if (i < 0) {
    return <Icon style={{ width: size, height: size }} title={title ?? itemName(id)} />;
  }
  const scale = size / ATLAS_CELL;
  const col = i % ATLAS_COLS;
  const row = Math.floor(i / ATLAS_COLS);
  return (
    <Icon
      title={title}
      style={{
        width: size,
        height: size,
        backgroundImage: `url(${ATLAS_URL})`,
        backgroundSize: `${ATLAS_COLS * ATLAS_CELL * scale}px ${ATLAS_ROWS * ATLAS_CELL * scale}px`,
        backgroundPosition: `-${col * size}px -${row * size}px`,
        imageRendering: scale >= 1 ? "pixelated" : "auto",
      }}
    />
  );
}
