import { useEffect, useState } from "react";
import { msg, t, tm } from "../i18n";
import { ThemeArt } from "../decor/Backdrop";
import type { Ipc, Theme, ThemeList } from "../ipc";
import { useWindowEvent } from "../lib/hooks";
import { applyTheme } from "./applyTheme";

/** Tên theme có sẵn, để dịch. Theme người dùng tự viết giữ nguyên tên. */
const BUILTIN: Record<string, string> = {
  light: msg("Sáng"),
  dark: msg("Tối"),
  "savvy-paper": msg("Giấy"),
  "savvy-sea": msg("Biển"),
  "savvy-blossom": msg("Hoa đào"),
  "savvy-midnight": msg("Đêm xanh"),
  "savvy-charcoal": msg("Than"),
  "savvy-violet": msg("Tím khói"),
  "savvy-spring": msg("Xuân"),
  "savvy-summer": msg("Hạ"),
  "savvy-autumn": msg("Thu"),
  "savvy-winter": msg("Đông"),
};

/** Cửa sổ thu nhỏ vẽ bằng màu của theme. */
function Preview({ theme }: { theme?: Theme }) {
  const { bg, panel, surface, line, mute, acc, folder } = theme?.tokens ?? {};
  return (
    <span style={{ background: bg }}>
      <b style={{ background: panel }}>
        <i style={{ background: acc }} />
        <i style={{ background: line }} />
      </b>
      <b style={{ background: surface }}>
        <i style={{ background: folder }} />
        <i style={{ background: mute }} />
        <i style={{ background: line }} />
        {theme && <ThemeArt id={theme.id} className="theme-art" color={acc} />}
      </b>
    </span>
  );
}

export function ThemePicker({ ipc, onTheme }: { ipc: Ipc; onTheme?(theme: Theme): void }) {
  const [list, setList] = useState<ThemeList>({ selected: "system", themes: [], problems: [] });
  const [windowsDark, setWindowsDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);

  // Đọc lại khi quay về cửa sổ, nên sửa file theme xong là thấy ngay.
  const load = () => void ipc.themes().then(setList);
  useEffect(load, [ipc]);
  useWindowEvent("focus", load);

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

  const card = (id: string, name: string, sides: (Theme | undefined)[]) => (
    <label key={id} className="theme-card">
      <input type="radio" name="theme" checked={list.selected === id} onChange={() => choose(id)} />
      <span className="theme-look" aria-hidden="true">
        {sides.map((t, i) => (
          <Preview key={i} theme={t} />
        ))}
      </span>
      <span>{name}</span>
    </label>
  );

  return (
    <div className="themes">
      <div className="theme-cards" role="radiogroup" aria-label={t("Giao diện")}>
        {card("system", t("Theo Windows"), ["light", "dark"].map((id) => list.themes.find((item) => item.id === id)))}
        {list.themes.map((item) => card(item.id, Object.hasOwn(BUILTIN, item.id) ? t(BUILTIN[item.id]) : item.name, [item]))}
        {missing && card(list.selected, t("{0} (đang lỗi)", list.selected), [undefined])}
      </div>
      {list.problems.length > 0 && (
        <details>
          <summary>{t("{0} theme lỗi", list.problems.length)}</summary>
          <ul>
            {list.problems.map((p) => (
              <li key={p.file}>
                {p.file}: {p.issues.map((i) => `${i.path} ${tm(i.message)}`.trim()).join("; ")}
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
