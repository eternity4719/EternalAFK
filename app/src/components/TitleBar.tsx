import { getCurrentWindow } from "@tauri-apps/api/window";
import { styled } from "@linaria/react";
import iconUrl from "../../src-tauri/icons/64x64.png";
import { IS_ANDROID, IS_DESKTOP } from "../ipc";

export type Page = "accounts" | "stats" | "settings" | "about";

const Bar = styled.header`
  position: relative;
  display: flex;
  align-items: stretch;
  height: var(--titlebar);
  flex: none;
  background: var(--bg-chrome);
  backdrop-filter: blur(10px);
  user-select: none;

  &::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 1px;
    background: linear-gradient(90deg, rgba(45, 212, 191, 0.5), var(--border) 45%, var(--border));
  }
`;

const Brand = styled.div`
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 18px 0 14px;

  img {
    width: 20px;
    height: 20px;
    image-rendering: pixelated;
    pointer-events: none;
  }

  strong {
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.06em;
    background: linear-gradient(90deg, #e6fffb, #5eead4 60%, #7dd3fc);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    pointer-events: none;
  }
`;

const Tabs = styled.nav`
  display: flex;
  align-items: stretch;
  gap: 2px;

  button {
    position: relative;
    padding: 0 clamp(10px, 3vw, 16px);
    border: 0;
    background: transparent;
    color: var(--text-3);
    font-size: 13px;
    cursor: pointer;
    transition: color 160ms var(--ease);
  }

  button:hover {
    color: var(--text);
  }

  button[aria-current="page"] {
    color: var(--text);
  }

  button[aria-current="page"]::after {
    content: "";
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 0;
    height: 2px;
    background: var(--accent-grad);
    box-shadow: 0 0 10px rgba(45, 212, 191, 0.6);
  }
`;

const Drag = styled.div`
  flex: 1;
`;

const Server = styled.button`
  @media (max-width: 760px) {
    display: none;
  }

  align-self: center;
  margin-right: 10px;
  height: 24px;
  padding: 0 10px;
  border: 1px solid rgba(251, 191, 36, 0.35);
  border-radius: 12px;
  background: var(--gold-soft);
  color: var(--gold);
  font-size: 12px;
  cursor: pointer;

  &:hover {
    background: rgba(251, 191, 36, 0.2);
  }
`;

const WinButtons = styled.div`
  display: flex;

  button {
    width: 46px;
    border: 0;
    background: transparent;
    color: var(--text-2);
    cursor: pointer;
    display: grid;
    place-items: center;
  }

  button:hover {
    background: var(--surface-3);
    color: var(--text);
  }

  button.close:hover {
    background: #c42b1c;
    color: #fff;
  }

  svg {
    width: 10px;
    height: 10px;
  }
`;

const PAGES: [Page, string][] = [
  ["accounts", "账号"],
  ["stats", "统计"],
  ["settings", "设置"],
  ["about", "关于"],
];

export function TitleBar({ page, onPage, onServerClick }: { page: Page; onPage: (p: Page) => void; onServerClick: () => void }) {
  return (
    <Bar data-tauri-drag-region>
      <Brand data-tauri-drag-region>
        <img src={iconUrl} alt="" />
        <strong>永恒挂机</strong>
      </Brand>
      <Tabs>
        {PAGES.map(([p, label]) => (
          <button key={p} type="button" aria-current={p === page ? "page" : undefined} onClick={() => onPage(p)}>
            {label}
          </button>
        ))}
      </Tabs>
      <Drag data-tauri-drag-region />
      {/* 安卓上一行放不下,官网入口在「关于」页;网页版在窄屏上也藏起来(CSS) */}
      {!IS_ANDROID && (
        <Server type="button" onClick={onServerClick} title="打开永恒世界服务器官网">
          永恒世界服务器 · 1.mcyyy.com
        </Server>
      )}
      {IS_DESKTOP && <WindowButtons />}
    </Bar>
  );
}

/** 电脑版右上角的窗口按钮(网页版、安卓版没有窗口) */
function WindowButtons() {
  const win = getCurrentWindow();
  return (
    <WinButtons>
        <button type="button" title="最小化" onClick={() => win.minimize()}>
          <svg viewBox="0 0 10 10">
            <path d="M0 5h10" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button type="button" title="最大化" onClick={() => win.toggleMaximize()}>
          <svg viewBox="0 0 10 10">
            <rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button type="button" className="close" title="关闭" onClick={() => win.close()}>
          <svg viewBox="0 0 10 10">
            <path d="M0 0l10 10M10 0L0 10" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
    </WinButtons>
  );
}
