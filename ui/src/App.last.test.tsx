import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import type { Dropping } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });

async function start(names = ["a.txt", "kho"]) {
  const ipc = fakeIpc(names, { folders: ["kho"] });
  let send: (drop: Dropping) => void = () => {};
  ipc.onDrop = async (handler) => ((send = handler), () => {});
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText(names[0]);
  const drag = async (type: Dropping["type"], element: Element) => {
    document.elementFromPoint = () => element;
    await act(async () => send({ type, paths: ["D:\\ngoai.txt"], x: 5, y: 6 }));
  };
  return { ipc, drag };
}

it("kéo bằng chuột phải thì thả xuống hỏi sao chép, di chuyển hay tạo lối tắt", async () => {
  const { ipc, drag } = await start();
  ipc.rightHeld = async () => true;
  const drop = vi.spyOn(ipc, "fileDrop");
  await drag("over", rowOf("kho"));
  await drag("drop", rowOf("kho"));
  expect(drop).not.toHaveBeenCalled();
  expect(screen.getAllByRole("menuitem").map((i) => i.getAttribute("aria-label"))).toEqual(["Chép vào đây", "Di chuyển vào đây", "Tạo lối tắt ở đây", "Hủy"]);
  fireEvent.click(screen.getByRole("menuitem", { name: "Tạo lối tắt ở đây" }));
  expect(drop).toHaveBeenCalledExactlyOnceWith(["D:\\ngoai.txt"], { session: 1, id: 1 }, "link");
});

it("giữ chuột phải rồi kéo một dòng thì cũng kéo file đi", async () => {
  const { ipc } = await start();
  const out = vi.spyOn(ipc, "startDrag");
  const cell = screen.getByText("a.txt");
  fireEvent.mouseDown(cell, { button: 2, clientX: 0, clientY: 0 });
  fireEvent.mouseMove(cell, { buttons: 2, clientX: 40, clientY: 0 });
  expect(out).toHaveBeenCalledOnce();
});

it("Thư viện liệt kê qua Shell của Windows", async () => {
  const { ipc } = await start();
  const list = vi.fn(async () => [{ name: "Tài liệu", parsing: "C:\\l\\Docs.library-ms", folder: true }]);
  ipc.shellList = list;
  fireEvent.click(screen.getByRole("button", { name: "Thư viện" }));
  fireEvent.doubleClick(await screen.findByText("Tài liệu"));
  // File .library-ms là thư viện, không phải thư mục trên đĩa.
  expect(list.mock.calls).toEqual([["shell:Libraries"], ["C:\\l\\Docs.library-ms"]]);
});

it("Gallery hiện ảnh mới nhất, bấm đúp để mở", async () => {
  const { ipc } = await start();
  ipc.gallery = async () => Array.from({ length: 70 }, (_, i) => ({ name: `anh${i}.jpg`, folder: "C:\\anh", modifiedMs: 0 }));
  ipc.photoThumb = vi.fn(async () => "data:image/png;base64,AAAA");
  const open = vi.spyOn(ipc, "openPath");
  fireEvent.click(screen.getByRole("button", { name: "Gallery" }));
  fireEvent.doubleClick(await screen.findByRole("button", { name: "anh0.jpg" }));
  expect(open).toHaveBeenCalledExactlyOnceWith("C:\\anh\\anh0.jpg");
  expect(screen.queryByRole("button", { name: "anh69.jpg" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Xem thêm" }));
  expect(screen.getByRole("button", { name: "anh69.jpg" })).toBeTruthy();
});

it("bấm cột Kích thước ảnh thì sắp theo cột đó, đọc xong thư mục thì gửi lại", async () => {
  localStorage.setItem("sfe.prefs", JSON.stringify({ columns: [{ id: "dimensions", width: 132 }] }));
  const { ipc } = await start();
  const sent = vi.spyOn(ipc, "setView");
  fireEvent.click(screen.getByRole("button", { name: /^Kích thước ảnh/ }));
  await vi.waitFor(() => expect(sent).toHaveBeenCalledWith(1, expect.objectContaining({ key: "dimensions" })));
});
