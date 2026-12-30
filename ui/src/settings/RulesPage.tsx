import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError, SortRule } from "../ipc";
import { Group } from "./parts";

const EMPTY: SortRule = { name: "", folder: "", ext: "", nameHas: "", textHas: "", fromSite: "", olderDays: 0, dest: "" };

/** Sorting rules. The app only suggests; files move only when the user clicks Apply. */
export function RulesPage({ ipc, currentFolder, open, onChange }: { ipc: Ipc; currentFolder: string; open: boolean; onChange(): void }) {
  // Block edits until loaded: saving over an empty list would wipe existing rules.
  const [rules, setRules] = useState<SortRule[]>();
  const [saving, setSaving] = useState(false);
  const [draft, setDraft] = useState(EMPTY);
  /** `null`: source folder input untouched, defaults to the currently open folder. */
  const [from, setFrom] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (open) void ipc.sortRules().then(setRules, (e: SfeError) => setProblem(e.message));
  }, [ipc, open]);
  // Home, Recycle Bin, etc. are virtual pages, not folders.
  const here = currentFolder.startsWith("sfe:") ? "" : currentFolder;
  const folder = from ?? here;
  const busy = !rules || saving;
  const save = (next: SortRule[], done?: () => void) => {
    setProblem("");
    setSaving(true);
    ipc.setSortRules(next).then(
      () => {
        setSaving(false);
        setRules(next);
        onChange();
        done?.();
      },
      (e: SfeError) => {
        setSaving(false);
        setProblem(e.message);
      },
    );
  };
  const input = (label: string, hint: string, value: string, change: (value: string) => void) => (
    <label className="set-line">
      <span>{label}</span>
      <input aria-label={label} placeholder={hint} value={value} onChange={(e) => change(e.target.value)} />
    </label>
  );
  const field = (label: string, key: "name" | "ext" | "nameHas" | "textHas" | "fromSite" | "dest", hint: string) => input(label, hint, draft[key], (value) => setDraft({ ...draft, [key]: value }));
  const said = (rule: SortRule) =>
    [rule.ext, rule.nameHas && t("tên có “{0}”", rule.nameHas), rule.textHas && t("nội dung có “{0}”", rule.textHas), rule.fromSite && t("tải từ {0}", rule.fromSite), rule.olderDays > 0 && t("cũ hơn {0} ngày", rule.olderDays)]
      .filter(Boolean)
      .join(", ");
  return (
    <Group title={t("Luật sắp xếp")} note={t("Mở thư mục có file khớp luật thì hiện nút để xem và chuyển. App không tự chuyển file.")}>
      {rules?.map((rule, i) => (
        <div key={`${i}-${rule.name}`} className="set-line">
          <div>
            <span>{rule.name}</span>
            <small>
              {rule.folder}: {said(rule)} → {rule.dest}
            </small>
          </div>
          <button type="button" className="secondary" aria-label={t("Xóa luật {0}", rule.name)} disabled={busy} onClick={() => save(rules.filter((_, at) => at !== i))}>
            {t("Xóa")}
          </button>
        </div>
      ))}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (busy) return;
          save([...rules, { ...draft, name: draft.name.trim(), folder: folder.trim() }], () => {
            setDraft(EMPTY);
            setFrom(null);
          });
        }}
      >
        {field(t("Tên luật"), "name", t("Hóa đơn điện"))}
        {input(t("Thư mục nguồn"), "C:\\...\\Downloads", folder, setFrom)}
        {field(t("Đuôi file"), "ext", "pdf;jpg")}
        {field(t("Tên có chữ"), "nameHas", "")}
        {field(t("Nội dung có chữ"), "textHas", t("hóa đơn"))}
        {field(t("Tải từ trang"), "fromSite", "github.com")}
        <label className="set-line">
          <span>{t("Cũ hơn (ngày)")}</span>
          <input aria-label={t("Cũ hơn (ngày)")} type="number" min={0} value={draft.olderDays} onChange={(e) => setDraft({ ...draft, olderDays: Math.max(0, Math.floor(Number(e.target.value) || 0)) })} />
        </label>
        {field(t("Chuyển vào"), "dest", t("Hóa đơn\\{nam}\\{thang}"))}
        <button type="submit" className="secondary" disabled={busy || !draft.name.trim() || !draft.dest.trim() || !folder.trim()}>
          {t("Thêm luật")}
        </button>
      </form>
      {problem && (
        <p className="warn" role="alert">
          {tm(problem)}
        </p>
      )}
    </Group>
  );
}
