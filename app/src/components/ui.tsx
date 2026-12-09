import { useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { styled } from "@linaria/react";

/** 浮在底色上的面板 */
export const Card = styled.section`
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px 16px;
  border: 1px solid var(--border);
  border-radius: var(--radius-l);
  background: var(--surface-panel);
  box-shadow: var(--highlight), var(--shadow-panel);
  animation: afk-rise 360ms var(--ease) both;
  min-width: 0;
`;

const Heading = styled.header`
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 22px;

  h2 {
    display: flex;
    align-items: center;
    gap: 9px;
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0.06em;
  }

  h2::before {
    content: "";
    flex: none;
    width: 7px;
    height: 7px;
    background: var(--accent-grad);
    box-shadow: 0 0 10px rgba(45, 212, 191, 0.55);
  }

  h2::after {
    content: "";
    flex: 1;
    height: 1px;
    background: linear-gradient(90deg, var(--border-strong), transparent);
  }
`;

export function CardTitle({ children, aside }: { children: ReactNode; aside?: ReactNode }) {
  return (
    <Heading>
      <h2>{children}</h2>
      {aside}
    </Heading>
  );
}

const ButtonBase = styled.button`
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius);
  background: var(--sheen), var(--raised);
  box-shadow: var(--highlight);
  color: var(--text);
  font-size: 13px;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color 160ms var(--ease),
    border-color 160ms var(--ease),
    transform 120ms var(--ease);

  &:hover:not(:disabled) {
    background-color: var(--raised-hover);
    border-color: var(--border-hover);
  }

  &:active:not(:disabled) {
    transform: translateY(1px);
  }

  &:disabled {
    opacity: 0.45;
    cursor: default;
  }

  &[data-variant="primary"] {
    border-color: transparent;
    background: var(--accent-grad);
    color: #04231f;
    font-weight: 600;
    box-shadow: var(--accent-glow);
  }

  &[data-variant="primary"]:hover:not(:disabled) {
    filter: brightness(1.08);
  }

  &[data-variant="danger"] {
    color: var(--danger);
  }

  &[data-variant="danger"]:hover:not(:disabled) {
    background-color: var(--danger-soft);
    border-color: rgba(248, 113, 113, 0.5);
  }

  &[data-variant="ghost"] {
    border-color: transparent;
    background: transparent;
    box-shadow: none;
    color: var(--text-2);
  }

  &[data-variant="ghost"]:hover:not(:disabled) {
    background: var(--surface-3);
    color: var(--text);
  }

  &[data-size="small"] {
    height: 26px;
    padding: 0 10px;
    font-size: 12px;
  }
`;

export function Button({
  variant,
  size,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "danger" | "ghost"; size?: "small" }) {
  return <ButtonBase type="button" data-variant={variant} data-size={size} {...rest} />;
}

/** 一行设置:左边标题和说明,右边控件 */
const FieldRow = styled.label`
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 4px 16px;
  padding: 9px 0;
  border-bottom: 1px solid rgba(78, 130, 150, 0.12);

  &:last-child {
    border-bottom: 0;
  }

  .label {
    font-size: 13px;
  }

  .hint {
    grid-column: 1;
    font-size: 12px;
    color: var(--text-3);
  }

  .control {
    grid-row: 1 / span 2;
    grid-column: 2;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  &[data-wide] {
    grid-template-columns: minmax(0, 1fr);
  }

  &[data-wide] .control {
    grid-row: auto;
    grid-column: 1;
  }

  /* 手机上左右排不下:控件挪到说明下面,只有开关这种小控件还留在右边 */
  @media (max-width: 640px) {
    &:not(:has(.control > :only-child input[type="checkbox"])) {
      grid-template-columns: minmax(0, 1fr);
    }

    &:not(:has(.control > :only-child input[type="checkbox"])) .control {
      grid-row: auto;
      grid-column: 1;
      flex-wrap: wrap;
    }
  }
`;

export function Field({ label, hint, children, wide }: { label: ReactNode; hint?: ReactNode; children: ReactNode; wide?: boolean }) {
  return (
    <FieldRow data-wide={wide ? "" : undefined}>
      <span className="label">{label}</span>
      {hint && <span className="hint">{hint}</span>}
      <span className="control">{children}</span>
    </FieldRow>
  );
}

export const Input = styled.input`
  height: 30px;
  min-width: 0;
  padding: 0 10px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius);
  background: var(--well);
  box-shadow: var(--well-shadow);
  color: var(--text);
  font-size: 13px;

  &:hover {
    border-color: var(--border-hover);
  }

  &[type="number"] {
    width: 84px;
    font-family: var(--mono);
  }

  &::placeholder {
    color: var(--text-3);
  }
`;

/**
 * 数字输入:打字时只存草稿(清空、打到一半、先打负号都行),离开输入框或按回车时再按上下限修正、保存。
 * 每按一个键就修正的话,清空会立刻变成下限,想打 30 打出来是 50,手机上尤其难用
 */
export function NumberInput({ value, min, max, step = 1, onChange, width = 84 }: { value: number; min: number; max: number; step?: number; onChange: (v: number) => void; width?: number }) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft === null) return;
    const v = Number(draft);
    if (draft.trim() !== "" && !Number.isNaN(v)) onChange(Math.max(min, Math.min(max, v)));
    setDraft(null);
  };
  return (
    <Input
      type="number"
      style={{ width }}
      value={draft ?? value}
      min={min}
      max={max}
      step={step}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}

export const Textarea = styled.textarea`
  width: 100%;
  min-height: 68px;
  padding: 7px 10px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius);
  background: var(--well);
  box-shadow: var(--well-shadow);
  color: var(--text);
  font-family: var(--mono);
  font-size: 12.5px;
  resize: vertical;
`;

export const Select = styled.select`
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius);
  background: var(--well);
  color: var(--text);
  font-size: 13px;

  option {
    background: var(--surface-2);
  }
`;

const SwitchBox = styled.span`
  position: relative;
  display: inline-block;
  width: 36px;
  height: 20px;
  flex: none;

  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  i {
    position: absolute;
    inset: 0;
    border-radius: 10px;
    background: var(--surface-3);
    border: 1px solid var(--border-strong);
    transition: background-color 160ms var(--ease);
    pointer-events: none;
  }

  i::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--text-2);
    transition: transform 160ms var(--ease), background-color 160ms var(--ease);
  }

  input:checked + i {
    background: var(--accent-2);
    border-color: transparent;
  }

  input:checked + i::after {
    transform: translateX(16px);
    background: #fff;
  }
`;

export function Switch({ checked, onChange, title }: { checked: boolean; onChange: (v: boolean) => void; title?: string }) {
  return (
    <SwitchBox title={title}>
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <i />
    </SwitchBox>
  );
}

/** 状态小标签 */
export const Tag = styled.span`
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius);
  background: var(--surface-3);
  color: var(--text-2);
  font-size: 11.5px;
  white-space: nowrap;

  &[data-tone="accent"] {
    background: var(--accent-soft);
    color: var(--accent);
  }

  &[data-tone="gold"] {
    background: var(--gold-soft);
    color: var(--gold);
  }

  &[data-tone="danger"] {
    background: var(--danger-soft);
    color: var(--danger);
  }

  &[data-tone="success"] {
    background: var(--success-soft);
    color: var(--success);
  }
`;

/** 横条(血量、饱食度、经验) */
const MeterBox = styled.div`
  display: grid;
  grid-template-columns: 34px 1fr auto;
  align-items: center;
  gap: 8px;
  font-size: 12px;

  /* 类名带 meter- 前缀:卡片里也有 .name 之类的样式,会漏进来 */
  .meter-name {
    color: var(--text-3);
  }

  .meter-bar {
    position: relative;
    height: 6px;
    border-radius: 3px;
    background: var(--well);
    overflow: hidden;
  }

  .meter-bar i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 3px;
    background: var(--color);
    transition: width 400ms var(--ease);
  }

  .meter-value {
    min-width: 52px;
    text-align: right;
    font-family: var(--mono);
    color: var(--text-2);
  }
`;

export function Meter({ name, value, max, color, text }: { name: string; value: number; max: number; color: string; text: string }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, (value / max) * 100)) : 0;
  return (
    <MeterBox style={{ ["--color" as string]: color }}>
      <span className="meter-name">{name}</span>
      <span className="meter-bar">
        <i style={{ width: `${pct}%` }} />
      </span>
      <span className="meter-value">{text}</span>
    </MeterBox>
  );
}

/** 分段切换 */
const SegBox = styled.div`
  display: inline-flex;
  padding: 2px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-l);
  background: var(--well);

  button {
    height: 26px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-3);
    font-size: 12.5px;
    cursor: pointer;
  }

  button:hover {
    color: var(--text);
  }

  button[aria-pressed="true"] {
    background: var(--surface-3);
    color: var(--text);
    box-shadow: var(--highlight);
  }
`;

export function Segmented<T extends string>({ value, options, onChange }: { value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <SegBox>
      {options.map(([v, label]) => (
        <button key={v} type="button" aria-pressed={v === value} onClick={() => onChange(v)}>
          {label}
        </button>
      ))}
    </SegBox>
  );
}

export const Empty = styled.div`
  padding: 28px 12px;
  text-align: center;
  color: var(--text-3);
  font-size: 13px;
`;

/** 盖住整个窗口的对话框 */
const Overlay = styled.div`
  position: fixed;
  inset: var(--titlebar) 0 0 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: rgba(2, 6, 10, 0.6);
  backdrop-filter: blur(3px);
  animation: afk-rise 200ms var(--ease) both;

  > section {
    width: min(440px, calc(100vw - 40px));
  }

  /* 内容多的弹窗(选生物):更宽,超高了里面自己滚 */
  > section[data-wide] {
    width: min(860px, calc(100vw - 40px));
    max-height: calc(100vh - var(--titlebar) - 40px);
    display: flex;
    flex-direction: column;
  }
`;

/** 弹窗挂到 body 上:放在卡片里的话,卡片入场动画留下的 transform 会让 fixed 定位相对卡片、层级也关在卡片里,被别的卡片挡住 */
export function Dialog({ children, onClose, wide }: { children: ReactNode; onClose: () => void; wide?: boolean }) {
  return createPortal(
    <Overlay onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <Card data-wide={wide || undefined}>{children}</Card>
    </Overlay>,
    document.body,
  );
}

/** 小数字统计格 */
export const StatGrid = styled.div`
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
  gap: 8px;

  > div {
    padding: 9px 11px;
    border: 1px solid rgba(78, 130, 150, 0.16);
    border-radius: var(--radius);
    background: rgba(7, 12, 18, 0.5);
  }

  span {
    display: block;
    font-size: 11.5px;
    color: var(--text-3);
  }

  b {
    display: block;
    margin-top: 2px;
    font-size: 18px;
    font-weight: 600;
    font-family: var(--mono);
    letter-spacing: -0.02em;
  }

  small {
    margin-left: 4px;
    font-size: 11px;
    font-weight: 400;
    color: var(--text-3);
  }
`;
