import { useEffect, useRef, useState } from "react";

/** 每隔 ms 调一次 fn,把结果放进 state;组件卸载或依赖变化就停 */
export function usePoll<T>(fn: () => Promise<T>, ms: number, deps: unknown[] = []): T | undefined {
  const [value, setValue] = useState<T>();
  const fnRef = useRef(fn);
  fnRef.current = fn;
  useEffect(() => {
    let alive = true;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const v = await fnRef.current();
        if (alive) setValue(v);
      } catch {
        // 后端偶尔忙,下一轮再拉
      }
      if (alive) timer = window.setTimeout(tick, ms);
    };
    tick();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ms, ...deps]);
  return value;
}

/** 值停止变化 ms 毫秒后才回调(设置改完自动保存用) */
export function useDebounced(callback: () => void, ms: number, deps: unknown[]) {
  const cbRef = useRef(callback);
  cbRef.current = callback;
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const t = window.setTimeout(() => cbRef.current(), ms);
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
}
