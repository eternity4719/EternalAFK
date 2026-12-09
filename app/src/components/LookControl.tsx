import { useRef } from "react";
import type { BotView, Mode } from "../ipc";
import { direction } from "../lib/format";
import { Button, Card, CardTitle, Field, NumberInput } from "./ui";

// 原版的角度:水平 0 朝南、90 朝西、180(-180)朝北、-90 朝东,往右转变大;俯仰 -90 朝天、90 朝地

/** 水平角规整到 -180~180 */
export function normYaw(yaw: number): number {
  return ((((yaw + 180) % 360) + 360) % 360) - 180;
}

/** 朝着相对自己 (dx, dz) 那一格的水平角 */
export function yawToward(dx: number, dz: number): number {
  return (-Math.atan2(dx, dz) * 180) / Math.PI;
}

const FACES: [string, number][] = [
  ["东", -90],
  ["南", 0],
  ["西", 90],
  ["北", 180],
];

const HINT: Record<Mode, string> = {
  fish: "钓鱼模式下转完会存成固定朝向(设置里能看到),重连后照这个方向抛竿",
  farm: "刷怪时一有怪就会转过去打,这里转的只在没怪时保持",
  idle: "转完一直保持,直到下次进服",
};

/** 转视角:左右转、抬头低头、朝东南西北、填角度。turn 由页面决定怎么转(钓鱼模式改设置,别的直接转) */
export function LookControl({ view, mode, turn }: { view: BotView; mode: Mode; turn: (yaw: number, pitch: number) => void }) {
  // 连着点的时候界面上的角度还没刷新(0.7 秒拉一次),接着上一次转到的地方算
  const last = useRef<{ yaw: number; pitch: number; at: number } | null>(null);
  const base = () => (last.current && Date.now() - last.current.at < 2000 ? last.current : { yaw: view.yaw, pitch: view.pitch });
  const go = (yaw: number, pitch: number) => {
    const y = Math.round(normYaw(yaw) * 10) / 10;
    const p = Math.round(Math.max(-90, Math.min(90, pitch)) * 10) / 10;
    last.current = { yaw: y, pitch: p, at: Date.now() };
    turn(y, p);
  };
  const yaw = normYaw(view.yaw);

  return (
    <Card>
      <CardTitle
        aside={
          <span style={{ fontSize: 12.5, color: "var(--text-2)" }}>
            朝{direction((yaw + 360 + 180) % 360)} · 水平 {Math.round(yaw)}° · 俯仰 {Math.round(view.pitch)}°
          </span>
        }
      >
        视角
      </CardTitle>
      <Field label="转动" hint={HINT[mode]}>
        <Button size="small" onClick={() => go(base().yaw - 45, base().pitch)}>
          ↺ 左转
        </Button>
        <Button size="small" onClick={() => go(base().yaw + 45, base().pitch)}>
          右转 ↻
        </Button>
        <Button size="small" onClick={() => go(base().yaw, base().pitch - 15)}>
          抬头
        </Button>
        <Button size="small" onClick={() => go(base().yaw, base().pitch + 15)}>
          低头
        </Button>
        <Button size="small" onClick={() => go(base().yaw, 0)}>
          平视
        </Button>
      </Field>
      <Field label="朝向" hint="也可以在地形图上点一下,转身朝那边">
        {FACES.map(([label, y]) => (
          <Button key={label} size="small" onClick={() => go(y, base().pitch)}>
            {label}
          </Button>
        ))}
      </Field>
      <Field label="角度(度)" hint="水平:0 南、90 西、180 北、-90 东;俯仰:正数往下看">
        <NumberInput value={Math.round(yaw)} min={-180} max={180} width={70} onChange={(v) => go(v, base().pitch)} />
        <NumberInput value={Math.round(view.pitch)} min={-90} max={90} width={70} onChange={(v) => go(base().yaw, v)} />
      </Field>
    </Card>
  );
}
