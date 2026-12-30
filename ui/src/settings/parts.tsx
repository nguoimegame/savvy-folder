import { type ReactNode, useId } from "react";

/** A named settings group. */
export function Group({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  const id = useId();
  return (
    <section className="set-group" role="group" aria-labelledby={id}>
      <h4 id={id}>{title}</h4>
      {note && <p className="mute">{note}</p>}
      <div className="set-card">{children}</div>
    </section>
  );
}

/** A row: label and description on the left, control on the right. */
export function Line({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  return (
    <div className="set-line">
      <div>
        <span>{title}</span>
        {note && <small>{note}</small>}
      </div>
      {children}
    </div>
  );
}

/** Toggle row; clicking anywhere on the row toggles it. */
export function Switch({ title, note, checked, onChange }: { title: string; note?: ReactNode; checked: boolean; onChange(on: boolean): void }) {
  const id = useId();
  return (
    <label className="set-line switch">
      <div>
        <span id={id}>{title}</span>
        {note && <small id={`${id}n`}>{note}</small>}
      </div>
      <input type="checkbox" aria-labelledby={id} aria-describedby={note ? `${id}n` : undefined} checked={checked} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}
