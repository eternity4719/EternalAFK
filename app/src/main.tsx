import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./global.css";
import App from "./App";
import { IS_ANDROID } from "./ipc";

// 全局样式里按平台区分(安卓要让开状态栏和底部手势条)
if (IS_ANDROID) document.documentElement.dataset.platform = "android";

// 右键菜单是浏览器的(刷新、检查之类),桌面程序里用不着;输入框里照常能用
window.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea, .log")) e.preventDefault();
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
