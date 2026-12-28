import { useEffect, useState } from "react";
import type { Ipc, ModelSettings, SfeError } from "../ipc";
import { Group, Switch } from "./parts";

/** Máy chủ model chạy trên máy này: app chỉ gọi `127.0.0.1`, không tải model giúp. */
export function ModelPage({ ipc }: { ipc: Ipc }) {
  const [model, setModel] = useState<ModelSettings>();
  const [problem, setProblem] = useState("");
  useEffect(() => void ipc.modelSettings().then(setModel, (e: SfeError) => setProblem(e.message)), [ipc]);
  if (!model) return problem ? <p className="warn">{problem}</p> : null;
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
    <Group title="Model trên máy" note="Cần LM Studio hoặc Ollama đang chạy trên máy này. Nội dung file không rời khỏi máy.">
      <Switch title="Dùng model trên máy" checked={model.enabled} onChange={(enabled) => change({ enabled })} />
      <label className="set-line">
        <div>
          <span>Cổng</span>
          <small>LM Studio: 1234. Ollama: 11434.</small>
        </div>
        <input aria-label="Cổng" type="number" min={1} max={65535} value={model.port} onChange={(e) => change({ port: Math.min(65535, Math.max(1, Number(e.target.value) || 1)) })} />
      </label>
      {field("Model tìm theo nghĩa", "embed", "Tên model embedding, ví dụ nomic-embed-text.")}
      {field("Model tóm tắt", "chat", "Tên model chat. Để trống thì app tự trích câu.")}
      {problem && (
        <p className="warn" role="alert">
          {problem}
        </p>
      )}
    </Group>
  );
}
