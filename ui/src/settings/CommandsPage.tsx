import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError, UserCommand } from "../ipc";
import { Group } from "./parts";

const EMPTY: UserCommand = { name: "", program: "", args: "" };

/** Lệnh người dùng tự đặt; chạy thẳng chương trình, không qua shell. */
export function CommandsPage({ ipc, commands, onChange }: { ipc: Ipc; commands: UserCommand[]; onChange(commands: UserCommand[]): void }) {
  const [draft, setDraft] = useState(EMPTY);
  const [problem, setProblem] = useState("");
  const [suggested, setSuggested] = useState<UserCommand[]>([]);
  useEffect(() => void ipc.extensionCommands().then(setSuggested, () => {}), [ipc]);
  const save = (next: UserCommand[]) => {
    setProblem("");
    ipc.setUserCommands(next).then(() => onChange(next), (e: SfeError) => setProblem(e.message));
  };
  const field = (label: string, key: keyof UserCommand, hint: string) => (
    <label className="set-line">
      <span>{label}</span>
      <input aria-label={label} placeholder={hint} value={draft[key]} onChange={(e) => setDraft({ ...draft, [key]: e.target.value })} />
    </label>
  );
  return (
    <Group title={t("Lệnh tự đặt")} note={t("Gọi từ bảng lệnh (Ctrl Shift P). {path}: mục đang chọn, {paths}: mọi mục đang chọn, {dir}: thư mục đang mở.")}>
      {commands.map((command) => (
        <div key={command.name} className="set-line">
          <div>
            <span>{command.name}</span>
            <small>
              {command.program} {command.args}
            </small>
          </div>
          <button type="button" className="secondary" aria-label={t("Xóa lệnh {0}", command.name)} onClick={() => save(commands.filter((c) => c.name !== command.name))}>
            {t("Xóa")}
          </button>
        </div>
      ))}
      {suggested
        .filter((s) => !commands.some((c) => c.name === s.name))
        .map((command) => (
          <div key={command.name} className="set-line">
            <div>
              <span>{command.name}</span>
              <small>{t("Extension đề xuất chạy: {0} {1}", command.program, command.args)}</small>
            </div>
            <button type="button" className="secondary" aria-label={t("Thêm lệnh {0}", command.name)} onClick={() => save([...commands, command])}>
              {t("Thêm")}
            </button>
          </div>
        ))}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          const command = { name: draft.name.trim(), program: draft.program.trim(), args: draft.args };
          if (!command.name || !command.program) return;
          save([...commands.filter((c) => c.name !== command.name), command]);
          setDraft(EMPTY);
        }}
      >
        {field(t("Tên lệnh"), "name", t("Mở bằng VS Code"))}
        {field(t("Chương trình"), "program", "C:\\...\\Code.exe")}
        {field(t("Tham số"), "args", "{paths}")}
        <button type="submit" className="secondary" disabled={!draft.name.trim() || !draft.program.trim()}>
          {t("Thêm lệnh")}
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
