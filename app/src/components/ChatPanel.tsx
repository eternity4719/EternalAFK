import { useEffect, useRef, useState } from "react";
import { styled } from "@linaria/react";
import { api, type ChatSpan, type LogLine } from "../ipc";
import { itemName } from "../lib/items";
import { Button, Input } from "./ui";

const Wrap = styled.div`
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-height: 0;

  .log {
    height: 380px;
    overflow: auto;
    padding: 8px 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-l);
    background: var(--well);
    box-shadow: var(--well-shadow);
    font-size: 12.5px;
    line-height: 1.65;
    user-select: text;
  }

  .line {
    white-space: pre-wrap;
    word-break: break-all;
  }

  .line time {
    margin-right: 8px;
    font-family: var(--mono);
    font-size: 11.5px;
    color: var(--text-3);
  }

  .line[data-kind="info"] {
    color: var(--text-2);
  }

  .line[data-kind="warn"] {
    color: var(--warn);
  }

  .line[data-kind="catch"] {
    color: #7dd3fc;
  }

  .line[data-kind="kill"] {
    color: #fca5a5;
  }

  .send {
    display: flex;
    gap: 8px;
  }

  .send input {
    flex: 1;
  }

  .hint {
    font-size: 12px;
    color: var(--text-3);
  }
`;

/** 内核记的渔获是物品 id,显示时换成中文名 */
function readable(l: LogLine): string {
  if (l.kind !== "catch") return l.text;
  const m = /^钓到 (\S+) ×(\d+)$/.exec(l.text);
  return m ? `钓到 ${itemName(m[1])} ×${m[2]}` : l.text;
}

/** 太暗的颜色(黑、深蓝、深灰)在深色背景上看不见,往白色提一提;游戏里聊天栏底下也是半透明黑,原样照搬一样看不清 */
function visible(hex: string): string {
  const n = parseInt(hex.slice(1), 16);
  const rgb = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  const luma = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255;
  if (luma >= 0.3) return hex;
  const mix = rgb.map((v) => Math.round(v + (255 - v) * 0.45));
  return `rgb(${mix.join(",")})`;
}

/** 按服务器给的颜色和样式一段段显示(聊天、界面标题、物品名字和说明都用它) */
export function McText({ spans }: { spans: ChatSpan[] }) {
  return spans.map((s, i) => (
    <span
      key={i}
      style={{
        color: s.c ? visible(s.c) : undefined,
        fontWeight: s.b ? 700 : undefined,
        fontStyle: s.i ? "italic" : undefined,
        textDecoration: [s.u && "underline", s.s && "line-through"].filter(Boolean).join(" ") || undefined,
      }}
    >
      {s.t}
    </span>
  ));
}

function chatContent(l: LogLine) {
  return l.spans?.length ? <McText spans={l.spans} /> : readable(l);
}

export function ChatPanel({ name, online }: { name: string; online: boolean }) {
  const [lines, setLines] = useState<LogLine[]>([]);
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  useEffect(() => {
    setLines([]);
    let alive = true;
    let after = 0;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const more = await api.logs(name, after);
        if (alive && more.length) {
          after = more[more.length - 1].seq;
          setLines((old) => [...old, ...more].slice(-600));
        }
      } catch {
        // 下一轮再拉
      }
      if (alive) timer = window.setTimeout(tick, 900);
    };
    tick();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [name]);

  // 用户往上翻看的时候不自动滚到底
  useEffect(() => {
    const el = box.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [lines]);

  const send = async () => {
    const t = text.trim();
    if (!t) return;
    try {
      await api.chat(name, t);
      setText("");
      setError("");
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <Wrap>
      <div
        className="log"
        ref={box}
        onScroll={(e) => {
          const el = e.currentTarget;
          stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
        }}
      >
        {lines.map((l) => (
          <div className="line" key={l.seq} data-kind={l.kind}>
            <time>{l.time}</time>
            {chatContent(l)}
          </div>
        ))}
        {lines.length === 0 && <div className="line" data-kind="info">还没有消息</div>}
      </div>
      <div className="send">
        <Input
          value={text}
          placeholder={online ? "发聊天,或者输入 / 开头的指令,回车发送" : "上线后才能发消息"}
          disabled={!online}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && send()}
        />
        <Button variant="primary" disabled={!online || !text.trim()} onClick={send}>
          发送
        </Button>
      </div>
      {error && <div className="hint" style={{ color: "var(--danger)" }}>{error}</div>}
    </Wrap>
  );
}
