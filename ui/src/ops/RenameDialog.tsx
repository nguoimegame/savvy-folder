import { useState } from "react";
import { formatCount } from "../listing/format";
import { Dialog } from "./Dialog";
import { planNames, type RenameItem, type RenameRule } from "./renamePlan";

/** Xem trước nhiều hơn thế này thì không ai đọc, chỉ làm chậm. */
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
      label="Đổi tên nhiều mục"
      title={`Đổi tên ${formatCount(items.length)} mục`}
      onClose={onClose}
      onSubmit={() => !error && changed && onDone(names)}
      actions={
        <button type="submit" className="primary" disabled={!!error || !changed}>
          Đổi tên {changed > 0 && changed}
        </button>
      }
    >
      <div className="fields">
        {field("Tìm", "find", "", true)}
        {field("Thay bằng", "replace", "")}
        {field("Mẫu tên", "pattern", "{name} {nn} {date}")}
        <label>
          Số bắt đầu
          <input type="number" min={0} value={rule.start} onChange={(e) => set({ start: Math.max(0, Number(e.target.value) || 0) })} />
        </label>
        <label>
          Chữ
          <select value={rule.letters} onChange={(e) => set({ letters: e.target.value as RenameRule["letters"] })}>
            <option value="keep">Giữ nguyên</option>
            <option value="lower">chữ thường</option>
            <option value="upper">CHỮ HOA</option>
            <option value="title">Hoa Đầu Từ</option>
          </select>
        </label>
        <label className="check">
          <input type="checkbox" checked={rule.regex} onChange={(e) => set({ regex: e.target.checked })} />
          Dùng regex
        </label>
      </div>
      <table aria-label="Xem trước">
        <tbody>
          {items.slice(0, SHOWN).map((item, i) => (
            <tr key={item.id} className={names[i] === item.name ? "mute" : undefined}>
              <td>{item.name}</td>
              <td>→ {names[i]}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {items.length > SHOWN && <p className="mute">…và {formatCount(items.length - SHOWN)} mục nữa</p>}
      {error && <p role="alert">{error}</p>}
    </Dialog>
  );
}
