import { useEffect, useState } from "react";
import type { Ipc, Props, SfeError } from "../ipc";

const FIELDS = [
  ["title", "Tiêu đề"],
  ["tags", "Thẻ (cách nhau bằng ;)"],
  ["comment", "Ghi chú"],
] as const;

/** Sửa tiêu đề, thẻ, xếp hạng, ghi chú. Loại file Windows không đọc được thuộc tính thì không hiện. */
export function EditProps({ ipc, session, id }: { ipc: Ipc; session: number; id: number }) {
  const [saved, setSaved] = useState<Props | null>(null);
  const [draft, setDraft] = useState<Props | null>(null);
  const [message, setMessage] = useState("");
  const take = (props: Props | null) => (setSaved(props), setDraft(props));
  useEffect(() => void ipc.itemProps(session, id).then(take, () => {}), [ipc, session, id]);
  if (!draft) return null;
  const changed = JSON.stringify(draft) !== JSON.stringify(saved);
  return (
    <details className="props">
      <summary>Thẻ và xếp hạng{saved?.stars ? ` · ${"★".repeat(saved.stars)}` : ""}</summary>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          setMessage("");
          void ipc.setItemProps(session, id, draft).then(
            () => ipc.itemProps(session, id).then((props) => (take(props), setMessage("Đã lưu"))),
            (error: SfeError) => setMessage(error.message),
          );
        }}
      >
        <div role="group" aria-label="Xếp hạng" className="stars">
          {[1, 2, 3, 4, 5].map((n) => (
            <button key={n} type="button" aria-label={`${n} sao`} aria-pressed={draft.stars >= n} onClick={() => setDraft({ ...draft, stars: draft.stars === n ? 0 : n })}>
              {draft.stars >= n ? "★" : "☆"}
            </button>
          ))}
        </div>
        {FIELDS.map(([key, label]) => (
          <label key={key}>
            <span>{label}</span>
            <input value={draft[key]} onChange={(e) => setDraft({ ...draft, [key]: e.target.value })} />
          </label>
        ))}
        <button type="submit" className="secondary" disabled={!changed}>
          Lưu thuộc tính
        </button>
        <span role="status">{message}</span>
      </form>
    </details>
  );
}
