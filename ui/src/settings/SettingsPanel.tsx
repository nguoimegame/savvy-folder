import { useEffect, useState } from "react";
import type { AiView, Ipc, SfeError, Theme, ThemeList } from "../ipc";
import { ThemePicker } from "../theme/ThemePicker";
import type { Prefs } from "./prefs";

interface Props {
  ipc: Ipc;
  open: boolean;
  /** Thư mục đang xem, để thêm nhanh vào danh sách AI được đọc. */
  currentFolder: string;
  onClose(): void;
  onTheme?(theme: Theme): void;
  prefs?: Prefs;
  onPrefs?(prefs: Prefs): void;
}

/** Luôn nằm trong trang (chỉ ẩn đi), vì bộ chọn giao diện bên trong áp theme ngay khi mở app. */
export function SettingsPanel({ ipc, open, currentFolder, onClose, onTheme, prefs, onPrefs }: Props) {
  const [ai, setAi] = useState<AiView>();
  const [typed, setTyped] = useState("");
  const [viewers, setViewers] = useState<ThemeList["problems"]>([]);
  const [problem, setProblem] = useState("");
  const [copied, setCopied] = useState<"" | "ok" | "failed">("");

  useEffect(() => {
    if (open) {
      void ipc.aiSettings().then(setAi);
      void ipc.extensionProblems().then(setViewers);
    }
    setProblem("");
    setCopied("");
  }, [ipc, open]);

  const change = (request: Promise<AiView>) => {
    setProblem("");
    request.then(setAi, (e: SfeError) => setProblem(e.message));
  };
  const config = () =>
    JSON.stringify({ mcpServers: { "smart-file-explorer": { command: ai?.mcpCommand, args: ["mcp"] } } }, null, 2);

  return (
    <div className="settings" role="dialog" aria-label="Cài đặt" hidden={!open}>
      <header>
        <h2>Cài đặt</h2>
        <button type="button" className="secondary" onClick={onClose}>
          Đóng
        </button>
      </header>

      <h3>Giao diện</h3>
      <ThemePicker ipc={ipc} onTheme={onTheme} />

      <h3>Hệ thống</h3>
      <DefaultExplorer ipc={ipc} />

      {prefs && (
        <>
          <h3>Hiển thị</h3>
          {(
            [
              ["hideExt", "Ẩn đuôi file"],
              ["showSystem", "Hiện file hệ thống (cần bật cả Hiện file ẩn)"],
              ["checkboxes", "Ô đánh dấu để chọn"],
            ] as const
          ).map(([key, label]) => (
            <label key={key} className="switch">
              <input type="checkbox" checked={prefs[key]} onChange={(e) => onPrefs?.({ ...prefs, [key]: e.target.checked })} />
              <span>{label}</span>
            </label>
          ))}
        </>
      )}

      {viewers.length > 0 && (
        <div className="themes">
          <details>
            <summary>{viewers.length} trình xem lỗi</summary>
            <ul>
              {viewers.map((p) => (
                <li key={p.file}>{`${p.file}: ${p.issues.map((i) => `${i.path} ${i.message}`.trim()).join("; ")}`}</li>
              ))}
            </ul>
          </details>
        </div>
      )}

      <h3>AI</h3>
      {ai?.broken && <p className="mute">Một file cài đặt hỏng đã được giữ lại ở {ai.broken}</p>}
      {ai && (
        <>
          <label className="switch">
            <input type="checkbox" checked={ai.enabled} onChange={(e) => change(ipc.setAiEnabled(e.target.checked))} />
            <span>
              Cho AI đọc các thư mục dưới đây. Nếu AI bạn dùng chạy trên đám mây, nội dung file nó đọc sẽ rời khỏi máy này.
            </span>
          </label>
          {ai.enabled && ai.roots.length === 0 && <p className="warn">Chọn ít nhất một thư mục.</p>}
          <ul>
            {ai.roots.map((root) => (
              <li key={root}>
                <span>{root}</span>
                <button type="button" className="secondary" aria-label={`Bỏ ${root}`} onClick={() => change(ipc.removeAiRoot(root))}>
                  Bỏ
                </button>
              </li>
            ))}
          </ul>
          <button type="button" className="secondary" onClick={() => change(ipc.addAiRoot(currentFolder))}>
            Thêm thư mục đang mở
          </button>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              change(ipc.addAiRoot(typed.trim()));
              setTyped("");
            }}
          >
            <input aria-label="Thư mục khác" placeholder="D:\Thư mục khác" value={typed} onChange={(e) => setTyped(e.target.value)} />
            <button type="submit" className="secondary">
              Thêm
            </button>
          </form>
          {problem && <p className="warn">{problem}</p>}
          <button
            type="button"
            className="primary"
            onClick={() => void navigator.clipboard.writeText(config()).then(() => setCopied("ok"), () => setCopied("failed"))}
          >
            Chép cấu hình MCP
          </button>
          {copied === "ok" && <span role="status"> Đã chép.</span>}
          {copied === "failed" && (
            <>
              <p className="warn">Không chép được. Hãy chọn và chép đoạn dưới đây.</p>
              <textarea aria-label="Cấu hình MCP" readOnly rows={8} value={config()} />
            </>
          )}
        </>
      )}
    </div>
  );
}

/** Đổi cài đặt Windows của người dùng hiện tại, nên chỉ làm khi họ bấm. */
function DefaultExplorer({ ipc }: { ipc: Ipc }) {
  const [on, setOn] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => void ipc.isDefaultExplorer().then(setOn, () => {}), [ipc]);
  const change = () => {
    setError("");
    void ipc.setDefaultExplorer(!on).then(
      () => setOn(!on),
      (failed: { message: string }) => setError(failed.message),
    );
  };
  return (
    <>
      <p>{on ? "Thư mục, ổ đĩa và Win E đang mở bằng app này." : "Thư mục, ổ đĩa và Win E đang mở bằng File Explorer."}</p>
      <button type="button" className="secondary" onClick={change}>
        {on ? "Trả lại cho File Explorer" : "Đặt app này làm mặc định"}
      </button>
      {error && <p role="alert">{error}</p>}
    </>
  );
}
