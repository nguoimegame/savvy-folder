import { useEffect, useState } from "react";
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
    <Group title="Lệnh tự đặt" note="Gọi từ bảng lệnh (Ctrl Shift P). {path}: mục đang chọn, {paths}: mọi mục đang chọn, {dir}: thư mục đang mở.">
      {commands.map((command) => (
        <div key={command.name} className="set-line">
          <div>
            <span>{command.name}</span>
            <small>
              {command.program} {command.args}
            </small>
          </div>
          <button type="button" className="secondary" aria-label={`Xóa lệnh ${command.name}`} onClick={() => save(commands.filter((c) => c.name !== command.name))}>
            Xóa
          </button>
        </div>
      ))}
      {suggested
        .filter((s) => !commands.some((c) => c.name === s.name))
        .map((command) => (
          <div key={command.name} className="set-line">
            <div>
              <span>{command.name}</span>
              <small>
                Extension đề xuất chạy: {command.program} {command.args}
              </small>
            </div>
            <button type="button" className="secondary" aria-label={`Thêm lệnh ${command.name}`} onClick={() => save([...commands, command])}>
              Thêm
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
        {field("Tên lệnh", "name", "Mở bằng VS Code")}
        {field("Chương trình", "program", "C:\\...\\Code.exe")}
        {field("Tham số", "args", "{paths}")}
        <button type="submit" className="secondary" disabled={!draft.name.trim() || !draft.program.trim()}>
          Thêm lệnh
        </button>
      </form>
      {problem && (
        <p className="warn" role="alert">
          {problem}
        </p>
      )}
    </Group>
  );
}
