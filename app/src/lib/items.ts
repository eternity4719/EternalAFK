// 物品图标图集和中文名(scripts/gen-items.py 生成)
import data from "../assets/items.json";
import atlasUrl from "../assets/items.webp";
import heads from "../assets/heads.json";
import headsUrl from "../assets/heads.webp";

const meta = data as { cols: number; cell: number; ids: string[]; names: Record<string, string>; entities: Record<string, string> };

const index = new Map(meta.ids.map((id, i) => [id, i]));

export const ATLAS_URL = atlasUrl;
export const ATLAS_COLS = meta.cols;
export const ATLAS_CELL = meta.cell;
export const ATLAS_ROWS = Math.ceil(meta.ids.length / meta.cols);

/** 物品在图集里的格位,没有的返回 -1 */
export function iconIndex(id: string): number {
  return index.get(id) ?? -1;
}

export function itemName(id: string): string {
  return meta.names[id] ?? id;
}

/** 生物的中文名(击杀统计用) */
export function entityName(id: string): string {
  return meta.entities[id] ?? itemName(id);
}

/** 所有物品 id,给"垃圾列表""食物黑名单"之类的输入提示用 */
export const ALL_ITEMS = meta.ids;
export const ALL_ENTITIES = Object.keys(meta.entities);

// 生物头像图集(scripts/gen-heads.py 生成),击杀统计用;没有头像的生物退回刷怪蛋
const headMeta = heads as { cols: number; cell: number; ids: string[] };
const headIndex = new Map(headMeta.ids.map((id, i) => [id, i]));

export const HEADS = {
  url: headsUrl,
  cols: headMeta.cols,
  cell: headMeta.cell,
  rows: Math.ceil(headMeta.ids.length / headMeta.cols),
};

/** 生物头像在图集里的格位,没有的返回 -1 */
export function headIndexOf(mob: string): number {
  return headIndex.get(mob) ?? -1;
}
