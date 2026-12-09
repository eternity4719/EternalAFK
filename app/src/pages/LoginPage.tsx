import { useState } from "react";
import { styled } from "@linaria/react";
import { web } from "../ipc";
import iconUrl from "../../src-tauri/icons/128x128.png";
import { Button, Card, Input } from "../components/ui";

const Wrap = styled.div`
  height: 100%;
  display: grid;
  place-items: center;
  padding: 16px;

  form {
    width: min(360px, 100%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }

  img {
    width: 72px;
    height: 72px;
    image-rendering: pixelated;
  }

  h1 {
    margin: 0;
    font-size: 20px;
  }

  p {
    margin: 0;
    font-size: 12.5px;
    color: var(--text-3);
    text-align: center;
  }

  input {
    width: 100%;
  }

  .error {
    color: var(--danger);
    font-size: 12.5px;
  }
`;

/** 网页版(Docker 版)的登录页:密码就是启动时设的 AFK_PASSWORD */
export function LoginPage({ onLogin }: { onLogin: () => void }) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (e: React.SyntheticEvent) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await web.login(password);
      onLogin();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Wrap>
      <Card>
        <form onSubmit={submit}>
          <img src={iconUrl} alt="" />
          <h1>永恒挂机</h1>
          <p>输入启动时设置的登录密码(环境变量 AFK_PASSWORD)</p>
          <Input type="password" autoFocus value={password} onChange={(e) => setPassword(e.target.value)} placeholder="登录密码" />
          {error && <span className="error">{error}</span>}
          <Button variant="primary" type="submit" disabled={busy || !password}>
            {busy ? "正在登录……" : "登录"}
          </Button>
        </form>
      </Card>
    </Wrap>
  );
}
