import { useEffect, useRef } from "react";
import { styled } from "@linaria/react";
import type { MapView as MapData } from "../ipc";
import { entityName, itemName } from "../lib/items";

const Wrap = styled.div`
  display: flex;
  gap: 16px;
  align-items: flex-start;
  flex-wrap: wrap;

  canvas {
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-l);
    image-rendering: pixelated;
    background: #0a0f14;
  }

  canvas[data-pick] {
    cursor: crosshair;
  }

  .side {
    flex: 1;
    min-width: 180px;
    font-size: 12.5px;
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 10px;
    color: var(--text-2);
  }

  .legend i {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 5px;
    border-radius: 50%;
    vertical-align: middle;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: 300px;
    overflow: auto;
  }

  li {
    display: flex;
    justify-content: space-between;
    padding: 4px 0;
    border-bottom: 1px solid rgba(78, 130, 150, 0.1);
    color: var(--text-2);
  }

  li b {
    font-weight: 500;
    color: var(--text);
  }
`;

const SCALE = 6;
const DOT_COLORS = { mob: "#f87171", player: "#60a5fa", item: "#fbbf24" } as const;

function shade(color: number, dh: number): string {
  const k = Math.max(0.55, Math.min(1.25, 1 + dh * 0.035));
  const r = Math.min(255, ((color >> 16) & 255) * k);
  const g = Math.min(255, ((color >> 8) & 255) * k);
  const b = Math.min(255, (color & 255) * k);
  return `rgb(${r | 0},${g | 0},${b | 0})`;
}

/** onPick:点了图上一处,给出相对自己的格数(东 +dx、南 +dz) */
export function MapView({ map, onPick }: { map: MapData; onPick?: (dx: number, dz: number) => void }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const px = map.size * SCALE;

  useEffect(() => {
    const ctx = ref.current?.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, px, px);
    for (let z = 0; z < map.size; z++) {
      for (let x = 0; x < map.size; x++) {
        const i = z * map.size + x;
        const c = map.colors[i];
        if (c < 0) continue;
        // 北边的格子更高就压暗一点,有立体感(和原版地图一样的思路)
        const north = z > 0 ? map.heights[i - map.size] : map.heights[i];
        ctx.fillStyle = shade(c, map.heights[i] - north);
        ctx.fillRect(x * SCALE, z * SCALE, SCALE, SCALE);
      }
    }
    const half = map.size / 2;
    for (const d of map.dots) {
      ctx.fillStyle = DOT_COLORS[d.kind];
      ctx.beginPath();
      ctx.arc((half + d.dx) * SCALE, (half + d.dz) * SCALE, d.kind === "player" ? 5 : 3.5, 0, Math.PI * 2);
      ctx.fill();
    }
    // 自己:白色箭头指着朝向(原版 yaw 0 = 南、90 = 西)
    const cx = half * SCALE;
    const rad = (map.yaw * Math.PI) / 180;
    const fx = -Math.sin(rad);
    const fz = Math.cos(rad);
    ctx.save();
    ctx.translate(cx, cx);
    ctx.rotate(Math.atan2(fz, fx));
    ctx.fillStyle = "#ffffff";
    ctx.strokeStyle = "#000";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(9, 0);
    ctx.lineTo(-6, 6);
    ctx.lineTo(-3, 0);
    ctx.lineTo(-6, -6);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }, [map, px]);

  const near = [...map.dots].sort((a, b) => a.dx * a.dx + a.dz * a.dz - (b.dx * b.dx + b.dz * b.dz)).slice(0, 40);
  return (
    <Wrap>
      <canvas
        ref={ref}
        width={px}
        height={px}
        style={{ width: px, height: px }}
        data-pick={onPick ? "" : undefined}
        onClick={(e) => {
          if (!onPick) return;
          // 按实际显示的大小换算(手机上画布可能被缩小)
          const r = e.currentTarget.getBoundingClientRect();
          const half = map.size / 2;
          onPick(((e.clientX - r.left) / r.width) * map.size - half, ((e.clientY - r.top) / r.height) * map.size - half);
        }}
      />
      <div className="side">
        <div className="legend">
          <span>
            <i style={{ background: DOT_COLORS.mob }} />生物
          </span>
          <span>
            <i style={{ background: DOT_COLORS.player }} />玩家
          </span>
          <span>
            <i style={{ background: DOT_COLORS.item }} />掉落物
          </span>
          <span>上北下南 · {map.size}×{map.size} 格</span>
        </div>
        <ul>
          {near.map((d, i) => (
            <li key={i}>
              <b>{d.kind === "player" ? d.label : d.kind === "item" ? itemName(d.label) : entityName(d.label)}</b>
              <span>{Math.round(Math.hypot(d.dx, d.dz))} 格</span>
            </li>
          ))}
          {near.length === 0 && <li>附近没有东西</li>}
        </ul>
      </div>
    </Wrap>
  );
}
