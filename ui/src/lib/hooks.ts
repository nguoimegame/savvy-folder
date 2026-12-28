import { type DependencyList, type RefObject, useEffect, useRef, useState } from "react";
import type { SfeError } from "../ipc";

/** Giá trị của lần vẽ mới nhất, cho những việc chạy sau lần vẽ đó. */
export function useLatest<T>(value: T): RefObject<T> {
  const latest = useRef(value);
  latest.current = value;
  return latest;
}

/** Nghe sự kiện của cửa sổ suốt lúc component còn đó; luôn gọi `listener` của lần vẽ mới nhất. */
export function useWindowEvent<K extends keyof WindowEventMap>(type: K, listener: (e: WindowEventMap[K]) => void, options?: AddEventListenerOptions) {
  const latest = useLatest(listener);
  useEffect(() => {
    const listen = (e: WindowEventMap[K]) => latest.current(e);
    window.addEventListener(type, listen, options);
    return () => window.removeEventListener(type, listen, options);
  }, []);
}

/** Gọi Rust khi `deps` đổi. Đổi rồi thì câu trả lời của lần trước bị bỏ. */
export function useLoaded<T>(load: () => Promise<T>, deps: DependencyList): { value?: T; error: string } {
  const [state, setState] = useState<{ value?: T; error: string }>({ error: "" });
  useEffect(() => {
    let stale = false;
    setState((old) => (old.value === undefined && !old.error ? old : { error: "" }));
    load().then(
      (value) => !stale && setState({ value, error: "" }),
      (e: SfeError) => !stale && setState({ error: e.message }),
    );
    return () => void (stale = true);
  }, deps);
  return state;
}

/** Hỏi đi hỏi lại mỗi `everyMs`, lần đầu ngay lúc hiện nếu `atOnce`. */
export function usePolled<T>(ask: () => Promise<T>, everyMs: number, atOnce: boolean): T | undefined {
  const [value, setValue] = useState<T>();
  const latest = useLatest(ask);
  useEffect(() => {
    let stale = false;
    const next = () => void latest.current().then((now) => !stale && setValue(now), () => {});
    if (atOnce) next();
    const timer = setInterval(next, everyMs);
    return () => {
      stale = true;
      clearInterval(timer);
    };
  }, []);
  return value;
}
