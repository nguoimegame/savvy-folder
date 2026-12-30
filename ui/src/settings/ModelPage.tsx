import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, ModelSettings, SfeError } from "../ipc";
import { Group, Switch } from "./parts";

/** Local model server on this machine: the app only calls `127.0.0.1` and never downloads models. */
export function ModelPage({ ipc }: { ipc: Ipc }) {
  const [model, setModel] = useState<ModelSettings>();
  const [problem, setProblem] = useState("");
  useEffect(() => void ipc.modelSettings().then(setModel, (e: SfeError) => setProblem(e.message)), [ipc]);
  if (!model) return problem ? <p className="warn">{tm(problem)}</p> : null;
  const change = (next: Partial<ModelSettings>) => {
    const settings = { ...model, ...next };
    setModel(settings);
    setProblem("");
    ipc.setModelSettings(settings).catch((e: SfeError) => setProblem(e.message));
  };
  const field = (label: string, key: "embed" | "chat", hint: string) => (
    <label className="set-line">
      <div>
        <span>{label}</span>
        <small>{hint}</small>
      </div>
      <input aria-label={label} value={model[key]} onChange={(e) => change({ [key]: e.target.value })} />
    </label>
  );
  return (
    <Group title={t("Model trên máy")} note={t("Cần LM Studio hoặc Ollama đang chạy trên máy này. Nội dung file không rời khỏi máy.")}>
      <Switch title={t("Dùng model trên máy")} checked={model.enabled} onChange={(enabled) => change({ enabled })} />
      <label className="set-line">
        <div>
          <span>{t("Cổng")}</span>
          <small>LM Studio: 1234. Ollama: 11434.</small>
        </div>
        <input aria-label={t("Cổng")} type="number" min={1} max={65535} value={model.port} onChange={(e) => change({ port: Math.min(65535, Math.max(1, Number(e.target.value) || 1)) })} />
      </label>
      {field(t("Model tìm theo nghĩa"), "embed", t("Tên model embedding, ví dụ nomic-embed-text."))}
      {field(t("Model tóm tắt"), "chat", t("Tên model chat. Để trống thì app tự trích câu."))}
      {problem && (
        <p className="warn" role="alert">
          {tm(problem)}
        </p>
      )}
    </Group>
  );
}
