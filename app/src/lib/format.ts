export function duration(secs: number): string {
  if (secs < 60) return `${Math.floor(secs)} 秒`;
  const m = Math.floor(secs / 60);
  if (m < 60) return `${m} 分钟`;
  const h = Math.floor(m / 60);
  if (h < 48) return `${h} 小时 ${m % 60} 分`;
  return `${Math.floor(h / 24)} 天 ${h % 24} 小时`;
}

export function num(n: number): string {
  if (n >= 100_000_000) return `${(n / 100_000_000).toFixed(1)} 亿`;
  if (n >= 10_000) return `${(n / 10_000).toFixed(1)} 万`;
  return Math.round(n).toLocaleString("zh-CN");
}

/** 方位角 → 八方位 */
export function direction(bearing: number): string {
  return ["北", "东北", "东", "东南", "南", "西南", "西", "西北"][Math.round(bearing / 45) % 8];
}

const WORLDS: Record<string, string> = { overworld: "主世界", the_nether: "下界", the_end: "末地" };

export function worldName(id: string): string {
  return WORLDS[id] ?? id;
}

export function sumValues(rec: Record<string, number> | undefined): number {
  return rec ? Object.values(rec).reduce((a, b) => a + b, 0) : 0;
}

/** 按数量从多到少 */
export function sortedEntries(rec: Record<string, number> | undefined): [string, number][] {
  return rec ? Object.entries(rec).sort((a, b) => b[1] - a[1]) : [];
}
