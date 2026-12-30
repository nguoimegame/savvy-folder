import { useState } from "react";
import { t } from "../i18n";
import { formatCount } from "../listing/format";
import { Dialog } from "./Dialog";
import { planNames, type RenameItem, type RenameRule } from "./renamePlan";

/** Previewing more than this is unreadable and only slows things down. */
const SHOWN = 200;

export function RenameDialog({ items, onDone, onClose }: { items: RenameItem[]; onDone(names: string[]): void; onClose(): void }) {
  const [rule, setRule] = useState<RenameRule>({ pattern: "{name}", find: "", replace: "", regex: false, start: 1, letters: "keep" });
  const { names, error } = planNames(items, rule);
  const changed = names.filter((name, i) => name !== items[i].name).length;
  const set = (change: Partial<RenameRule>) => setRule({ ...rule, ...change });
  const field = (label: string, key: "pattern" | "find" | "replace", hint: string, auto = false) => (
    <label>
      {label}
      <input autoFocus={auto} value={rule[key]} placeholder={hint} onChange={(e) => set({ [key]: e.target.value })} />
    </label>
  );
  return (
    <Dialog
      label={t("Đổi tên nhiều mục")}
      title={t("Đổi tên {0} mục", formatCount(items.length))}
      onClose={onClose}
      onSubmit={() => !error && changed && onDone(names)}
      actions={
        <button type="submit" className="primary" disabled={!!error || !changed}>
          {changed > 0 ? t("Đổi tên {0}", changed) : t("Đổi tên")}
        </button>
      }
    >
      <div className="fields">
        {field(t("Tìm"), "find", "", true)}
        {field(t("Thay bằng"), "replace", "")}
        {field(t("Mẫu tên"), "pattern", "{name} {nn} {date}")}
        <label>
          {t("Số bắt đầu")}
          <input type="number" min={0} value={rule.start} onChange={(e) => set({ start: Math.max(0, Number(e.target.value) || 0) })} />
        </label>
        <label>
          {t("Chữ")}
          <select value={rule.letters} onChange={(e) => set({ letters: e.target.value as RenameRule["letters"] })}>
            <option value="keep">{t("Giữ nguyên")}</option>
            <option value="lower">{t("chữ thường")}</option>
            <option value="upper">{t("CHỮ HOA")}</option>
            <option value="title">{t("Hoa Đầu Từ")}</option>
          </select>
        </label>
        <label className="check">
          <input type="checkbox" checked={rule.regex} onChange={(e) => set({ regex: e.target.checked })} />
          {t("Dùng regex")}
        </label>
      </div>
      <table aria-label={t("Xem trước")}>
        <tbody>
          {items.slice(0, SHOWN).map((item, i) => (
            <tr key={item.id} className={names[i] === item.name ? "mute" : undefined}>
              <td>{item.name}</td>
              <td>→ {names[i]}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {items.length > SHOWN && <p className="mute">{t("…và {0} mục nữa", formatCount(items.length - SHOWN))}</p>}
      {error && <p role="alert">{error}</p>}
    </Dialog>
  );
}
