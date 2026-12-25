import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { App } from "../App";
import type { Manifest } from "../ipc";
import { fakeIpc } from "../listing/fakeIpc";

const manifest: Manifest = { api: 1, id: "text", name: "Văn bản", version: "1", entry: "index.html", extensions: ["txt"], maxBytes: 100 };

it("chọn một file thì mở trình xem, chọn thêm thì đóng", async () => {
  const ipc = fakeIpc(["f0", "f1"]);
  ipc.viewerFor = async () => manifest;
  render(<App ipc={ipc} initialPath="C:\x" />);
  fireEvent.click(await screen.findByText("f1"));
  expect(await screen.findByTitle("Văn bản")).toBeTruthy();
  fireEvent.click(screen.getByText("f0"), { ctrlKey: true });
  expect(screen.queryByTitle("Văn bản")).toBeNull();
  expect(screen.getByText("Đang chọn 2 mục")).toBeTruthy();
});
