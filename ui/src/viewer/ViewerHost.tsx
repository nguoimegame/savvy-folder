import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, Manifest, Row, Theme } from "../ipc";
import { CloudGate } from "../details/CloudGate";
import { formatSize } from "../listing/format";
import { Frame } from "./Frame";

interface Props {
  ipc: Ipc;
  session: number;
  row: Row;
  theme?: Theme;
}

/** Viewer for a single file. Switching files resets all state. */
export function ViewerHost(props: Props) {
  return <Viewer key={`${props.session}:${props.row.id}`} {...props} />;
}

function Viewer({ ipc, session, row, theme }: Props) {
  const [manifest, setManifest] = useState<Manifest | null>();
  const [attempt, setAttempt] = useState(0);
  const [failure, setFailure] = useState("");

  useEffect(() => void ipc.viewerFor(row.ext).then(setManifest), [ipc, row.ext]);

  if (manifest === undefined) return null;
  if (manifest === null)
    return <p className="mute">{row.ext ? t("Chưa có trình xem cho file .{0}", row.ext) : t("Chưa có trình xem cho file không có đuôi")}</p>;
  return (
    <CloudGate row={row}>
      {failure ? (
        <div className="viewer-failed">
          <p>{tm(failure)}</p>
          <button
            type="button"
            className="primary"
            onClick={() => {
              setFailure("");
              setAttempt((n) => n + 1);
            }}
          >
            {t("Thử lại")}
          </button>
        </div>
      ) : (
        <div className="viewer">
          {row.size !== null && row.size > manifest.maxBytes && <p className="mute">{t("Đang hiện {0} đầu", formatSize(manifest.maxBytes))}</p>}
          <Frame
            key={attempt}
            manifest={manifest}
            page={manifest}
            theme={theme}
            opening={{ file: { name: row.name, ext: row.ext, size: row.size ?? 0 } }}
            answer={(request) => (request.type === "read" ? ipc.readRange(session, row.id, request.offset, request.len) : undefined)}
            onFail={setFailure}
          />
        </div>
      )}
    </CloudGate>
  );
}
