import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { IndexView, Ipc, SfeError } from "../ipc";
import { formatCount } from "../listing/format";
import { Group, Switch } from "./parts";

/** Folders pre-read in the background so OCR and semantic search return results immediately. */
export function IndexPage({ ipc, currentFolder, open }: { ipc: Ipc; currentFolder: string; open: boolean }) {
  const [index, setIndex] = useState<IndexView>();
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (open) void ipc.indexSettings().then(setIndex, (e: SfeError) => setProblem(e.message));
  }, [ipc, open]);
  if (!index) return problem ? <p className="warn">{tm(problem)}</p> : null;
  const change = (enabled: boolean, roots: string[]) => {
    setProblem("");
    ipc.setIndexSettings(enabled, roots).then(setIndex, (e: SfeError) => setProblem(e.message));
  };
  const { images, imagesTotal, documents, documentsTotal } = index.progress;
  return (
    <>
      <Group title={t("Chỉ mục nền")} note={t("App đọc trước ảnh, PDF và tài liệu khi máy rảnh. Chữ đọc được lưu trên máy này.")}>
        <Switch title={t("Đọc trước các thư mục dưới đây")} checked={index.enabled} onChange={(on) => change(on, index.roots)} />
      </Group>
      <Group title={t("Thư mục được đọc trước")}>
        <ul>
          {index.roots.map((root) => (
            <li key={root} className="set-line">
              <span>{root}</span>
              <button type="button" className="secondary" aria-label={t("Bỏ {0}", root)} onClick={() => change(index.enabled, index.roots.filter((r) => r !== root))}>
                {t("Bỏ")}
              </button>
            </li>
          ))}
        </ul>
        {/* Home, Recycle Bin, etc. are virtual pages, not folders. */}
        <button type="button" className="secondary" disabled={currentFolder.startsWith("sfe:") || index.roots.some((r) => r.toLowerCase() === currentFolder.toLowerCase())} onClick={() => change(index.enabled, [...index.roots, currentFolder])}>
          {t("Thêm thư mục đang mở")}
        </button>
        {imagesTotal > 0 && <p className="mute">{t("Đã đọc {0}/{1} ảnh và PDF.", formatCount(images), formatCount(imagesTotal))}</p>}
        {documentsTotal > 0 && <p className="mute">{t("Đã đọc {0}/{1} tài liệu.", formatCount(documents), formatCount(documentsTotal))}</p>}
        {problem && (
          <p className="warn" role="alert">
            {tm(problem)}
          </p>
        )}
      </Group>
    </>
  );
}
