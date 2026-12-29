import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError, SortRule } from "../ipc";
import { Group } from "./parts";

const EMPTY: SortRule = { name: "", folder: "", ext: "", nameHas: "", textHas: "", olderDays: 0, dest: "" };

/** Luật tự sắp xếp. App chỉ đề xuất; file được chuyển khi người dùng bấm Áp dụng. */
export function RulesPage({ ipc, currentFolder, open, onChange }: { ipc: Ipc; currentFolder: string; open: boolean; onChange(): void }) {
  const [rules, setRules] = useState<SortRule[]>([]);
  const [draft, setDraft] = useState(EMPTY);
  const [problem, setProblem] = useState("");
  useEffect(() => void ipc.sortRules().then(setRules, (e: SfeError) => setProblem(e.message)), [ipc, open]);
  // Home, Thùng rác... là trang ảo, không phải thư mục.
  const here = currentFolder.startsWith("sfe:") ? "" : currentFolder;
  const folder = draft.folder || here;
  const save = (next: SortRule[], done?: () => void) => {
    setProblem("");
    ipc.setSortRules(next).then(
      () => {
        setRules(next);
        onChange();
        done?.();
      },
      (e: SfeError) => setProblem(e.message),
    );
  };
  const field = (label: string, key: "name" | "folder" | "ext" | "nameHas" | "textHas" | "dest", hint: string, value = draft[key]) => (
    <label className="set-line">
      <span>{label}</span>
      <input aria-label={label} placeholder={hint} value={value} onChange={(e) => setDraft({ ...draft, [key]: e.target.value })} />
    </label>
  );
  const said = (rule: SortRule) =>
    [rule.ext, rule.nameHas && t("tên có “{0}”", rule.nameHas), rule.textHas && t("nội dung có “{0}”", rule.textHas), rule.olderDays > 0 && t("cũ hơn {0} ngày", rule.olderDays)]
      .filter(Boolean)
      .join(", ");
  return (
    <Group title={t("Luật sắp xếp")} note={t("Mở thư mục có file khớp luật thì hiện nút để xem và chuyển. App không tự chuyển file.")}>
      {rules.map((rule, i) => (
        <div key={`${i}-${rule.name}`} className="set-line">
          <div>
            <span>{rule.name}</span>
            <small>
              {rule.folder}: {said(rule)} → {rule.dest}
            </small>
          </div>
          <button type="button" className="secondary" aria-label={t("Xóa luật {0}", rule.name)} onClick={() => save(rules.filter((_, at) => at !== i))}>
            {t("Xóa")}
          </button>
        </div>
      ))}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          save([...rules, { ...draft, name: draft.name.trim(), folder }], () => setDraft(EMPTY));
        }}
      >
        {field(t("Tên luật"), "name", t("Hóa đơn điện"))}
        {field(t("Thư mục nguồn"), "folder", "C:\\...\\Downloads", folder)}
        {field(t("Đuôi file"), "ext", "pdf;jpg")}
        {field(t("Tên có chữ"), "nameHas", "")}
        {field(t("Nội dung có chữ"), "textHas", t("hóa đơn"))}
        <label className="set-line">
          <span>{t("Cũ hơn (ngày)")}</span>
          <input aria-label={t("Cũ hơn (ngày)")} type="number" min={0} value={draft.olderDays} onChange={(e) => setDraft({ ...draft, olderDays: Math.max(0, Math.floor(Number(e.target.value) || 0)) })} />
        </label>
        {field(t("Chuyển vào"), "dest", t("Hóa đơn\\{nam}\\{thang}"))}
        <button type="submit" className="secondary" disabled={!draft.name.trim() || !draft.dest.trim() || !folder}>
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
