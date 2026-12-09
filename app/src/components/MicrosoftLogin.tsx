import { useEffect, useRef, useState } from "react";
import { styled } from "@linaria/react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api } from "../ipc";
import { Button } from "./ui";

const Box = styled.div`
  display: flex;
  flex-direction: column;
  gap: 8px;
  font-size: 12.5px;
  color: var(--text-2);

  .code {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .code b {
    font-family: var(--mono);
    font-size: 22px;
    letter-spacing: 3px;
    color: var(--text);
    user-select: all;
  }

  .error {
    color: var(--danger);
  }
`;

type Step = { kind: "idle" } | { kind: "asking" } | { kind: "waiting"; code: string; url: string };

/**
 * 微软正版登录:和官方启动器的「用代码登录」一样。点按钮要一串登录码、打开微软登录页,
 * 玩家在浏览器里登微软账号、确认这串码,这边拿到游戏名就回调。关掉(组件卸载)就不等了。
 */
export function MicrosoftLogin({ label = "登录微软账号", onDone }: { label?: string; onDone: (name: string) => void }) {
  const [step, setStep] = useState<Step>({ kind: "idle" });
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  // 卸载(关了弹窗、切回离线)以后就别再开浏览器、别再等了
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      void api.msLoginCancel();
    };
  }, []);

  const start = async () => {
    setError("");
    setDone("");
    setStep({ kind: "asking" });
    try {
      const { code, url } = await api.msLoginStart();
      // 要登录码要好几秒,这期间弹窗可能已经关了:卸载时的取消比这里早,登录码还没存上,得再取消一次
      if (!alive.current) {
        void api.msLoginCancel();
        return;
      }
      setStep({ kind: "waiting", code, url });
      openUrl(url);
      const name = await api.msLoginWait();
      setStep({ kind: "idle" });
      onDone(name);
      setDone(`已登录 ${name}`);
    } catch (e) {
      setStep({ kind: "idle" });
      const msg = e instanceof Error ? e.message : String(e);
      if (msg !== "已取消") setError(msg);
    }
  };

  if (step.kind === "waiting") {
    return (
      <Box>
        <div className="code">
          <b>{step.code}</b>
          <Button size="small" variant="ghost" onClick={() => navigator.clipboard.writeText(step.code)}>
            复制
          </Button>
          <Button size="small" variant="ghost" onClick={() => openUrl(step.url)}>
            重新打开登录页
          </Button>
        </div>
        <span>已经在浏览器里打开了微软登录页。登录买了 Minecraft 的那个微软账号,看到的码和上面这串一样就点确认。登好了这里会自动接上。</span>
      </Box>
    );
  }
  return (
    <Box>
      <div>
        <Button variant="primary" onClick={start} disabled={step.kind === "asking"}>
          {step.kind === "asking" ? "正在要登录码……" : label}
        </Button>
      </div>
      {done && <span>{done}</span>}
      {error && <span className="error">{error}</span>}
    </Box>
  );
}
