import { useCallback, useEffect, useRef, useState } from "react";
import { styled } from "@linaria/react";
import { api, IS_WEB, LOGGED_OUT_EVENT, openExternal, web, type AccountConfig, type AppConfig, type AppInfo, type BotView } from "./ipc";
import { LoginPage } from "./pages/LoginPage";
import { usePoll } from "./hooks";
import { TitleBar, type Page } from "./components/TitleBar";
import { AccountsPage } from "./pages/AccountsPage";
import { AccountPage } from "./pages/AccountPage";
import { StatsPage } from "./pages/StatsPage";
import { SettingsPage } from "./pages/SettingsPage";
import { AboutPage, SITE } from "./pages/AboutPage";

const Shell = styled.div`
  display: flex;
  flex-direction: column;
  height: 100%;
`;

const Main = styled.main`
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 18px clamp(10px, 3vw, 20px) 28px;
`;

const Toast = styled.div`
  position: fixed;
  right: 18px;
  bottom: 16px;
  z-index: 60;
  padding: 8px 14px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-l);
  background: var(--surface-2);
  box-shadow: var(--shadow-panel);
  font-size: 12.5px;
  animation: afk-rise 200ms var(--ease) both;

  &[data-tone="error"] {
    border-color: rgba(248, 113, 113, 0.5);
    color: var(--danger);
  }
`;

const Notice = styled.div`
  margin-bottom: 14px;
  padding: 10px 14px;
  border: 1px solid rgba(251, 191, 36, 0.4);
  border-radius: var(--radius-l);
  background: var(--gold-soft);
  color: var(--gold);
  font-size: 13px;
`;

/** 网页版先过登录;电脑版、安卓版直接进 */
export default function App() {
  const [loggedIn, setLoggedIn] = useState<boolean | null>(IS_WEB ? null : true);
  useEffect(() => {
    if (!IS_WEB) return;
    web
      .session()
      .then((s) => setLoggedIn(s.logged_in))
      .catch(() => setLoggedIn(false));
    const out = () => setLoggedIn(false);
    window.addEventListener(LOGGED_OUT_EVENT, out);
    return () => window.removeEventListener(LOGGED_OUT_EVENT, out);
  }, []);
  if (loggedIn === null) return null;
  if (!loggedIn) return <LoginPage onLogin={() => setLoggedIn(true)} />;
  return <Workbench />;
}

function Workbench() {
  const [page, setPage] = useState<Page>("accounts");
  const [open, setOpen] = useState<string | null>(null);
  const [config, setConfig] = useState<AppConfig>();
  const [info, setInfo] = useState<AppInfo>();
  const [toast, setToast] = useState<{ text: string; error?: boolean } | null>(null);
  const views = usePoll<BotView[]>(() => api.views(), 700) ?? [];
  const saveTimer = useRef<number>(undefined);

  useEffect(() => {
    api.config().then(setConfig);
    api.appInfo().then(setInfo);
  }, []);

  const flash = useCallback((text: string, error?: boolean) => {
    setToast({ text, error });
    window.setTimeout(() => setToast(null), error ? 4000 : 1600);
  }, []);

  /** 改设置:界面立刻更新,停手 400ms 后落盘并发给引擎(引擎当场生效) */
  const update = useCallback(
    (next: AppConfig) => {
      // 地址改了要说清楚改成了什么,别只弹一个「已保存」
      const serverChanged = config !== undefined && next.server !== config.server;
      const moved = next.accounts.find((a) => config?.accounts.some((o) => o.name === a.name && o.server !== a.server));
      const message = serverChanged
        ? `默认服务器已改成 ${next.server},没单独填服务器的号下次上线生效`
        : moved
          ? `${moved.name} 的服务器已改成 ${moved.server || `默认的 ${next.server}`},下次上线生效`
          : "已保存";
      setConfig(next);
      window.clearTimeout(saveTimer.current);
      saveTimer.current = window.setTimeout(() => {
        api
          .saveConfig(next)
          .then(() => flash(message))
          .catch((e) => flash(String(e), true));
      }, 400);
    },
    [flash, config],
  );

  if (!config) return null;

  const setAccount = (name: string, a: AccountConfig) => update({ ...config, accounts: config.accounts.map((x) => (x.name === name ? a : x)) });
  const addAccount = async (a: AccountConfig) => {
    const next = { ...config, accounts: [...config.accounts, a] };
    await api.saveConfig(next);
    setConfig(next);
    flash(`已添加 ${a.name}`);
  };
  const deleteAccount = (name: string) => {
    api.stop(name);
    update({ ...config, accounts: config.accounts.filter((a) => a.name !== name) });
    setOpen(null);
  };

  const openAccount = open ? config.accounts.find((a) => a.name === open) : undefined;

  return (
    <Shell>
      <TitleBar
        page={page}
        onPage={(p) => {
          setPage(p);
          setOpen(null);
        }}
        onServerClick={() => openExternal(SITE)}
      />
      <Main>
        {info?.broken_config && page === "accounts" && (
          <Notice>
            配置文件读不出来(可能是手改时打错了,或者用旧版程序打开了新版的配置),先用了默认设置。原来的文件改名成 {info.broken_config}
            留在数据文件夹里,修好后改回 config.json 再重开程序就能恢复。
          </Notice>
        )}
        {info?.password_lost && page === "accounts" && (
          <Notice>这份配置是从别的电脑拷过来的,密码是按原来那台电脑加密的,这里解不开。请在每个号的「设置」里重新填一下登录密码。</Notice>
        )}
        {page === "accounts" &&
          (openAccount ? (
            <AccountPage
              name={openAccount.name}
              view={views.find((v) => v.name === openAccount.name)}
              account={openAccount}
              defaultServer={config.server}
              onBack={() => setOpen(null)}
              onChange={(a) => setAccount(openAccount.name, a)}
              onDelete={() => deleteAccount(openAccount.name)}
            />
          ) : (
            <AccountsPage views={views} config={config} onOpen={setOpen} onAdd={addAccount} />
          ))}
        {page === "stats" && <StatsPage names={config.accounts.map((a) => a.name)} />}
        {page === "settings" && <SettingsPage config={config} info={info} onChange={update} />}
        {page === "about" && <AboutPage info={info} />}
      </Main>
      {toast && <Toast data-tone={toast.error ? "error" : undefined}>{toast.text}</Toast>}
    </Shell>
  );
}
