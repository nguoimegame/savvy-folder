import { useEffect, useState } from "react";
import type { Ipc, Theme, ThemeList } from "../ipc";
import { applyTheme } from "./applyTheme";

export function ThemePicker({ ipc, onTheme }: { ipc: Ipc; onTheme?(theme: Theme): void }) {
  const [list, setList] = useState<ThemeList>({ selected: "system", themes: [], problems: [] });
  const [windowsDark, setWindowsDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);

  useEffect(() => {
    // Đọc lại khi quay về cửa sổ, nên sửa file theme xong là thấy ngay.
    const load = () => void ipc.themes().then(setList);
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [ipc]);

  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const change = (e: MediaQueryListEvent) => setWindowsDark(e.matches);
    query.addEventListener("change", change);
    return () => query.removeEventListener("change", change);
  }, []);

  const wanted = list.selected === "system" ? (windowsDark ? "dark" : "light") : list.selected;
  const theme = list.themes.find((t) => t.id === wanted);
  // Đọc lại cho ra đối tượng mới dù nội dung như cũ, nên so theo nội dung.
  const themeKey = theme && JSON.stringify(theme);
  useEffect(() => {
    // Theme đang chọn bị lỗi thì không đụng đến màu hiện tại.
    if (!theme) return;
    applyTheme(document.documentElement, theme);
    onTheme?.(theme);
  }, [themeKey]);

  const choose = (id: string) => {
    setList((now) => ({ ...now, selected: id }));
    void ipc.setTheme(id);
  };
  const missing = list.selected !== "system" && list.themes.length > 0 && !theme;

  return (
    <div className="themes">
      <select aria-label="Giao diện" value={list.selected} onChange={(e) => choose(e.target.value)}>
        <option value="system">Theo Windows</option>
        {list.themes.map((t) => (
          <option key={t.id} value={t.id}>
            {t.name}
          </option>
        ))}
        {missing && <option value={list.selected}>{list.selected} (đang lỗi)</option>}
      </select>
      {list.problems.length > 0 && (
        <details>
          <summary>{list.problems.length} theme lỗi</summary>
          <ul>
            {list.problems.map((p) => (
              <li key={p.file}>
                {p.file}: {p.issues.map((i) => `${i.path} ${i.message}`.trim()).join("; ")}
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
