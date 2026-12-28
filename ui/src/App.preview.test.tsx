import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });

it("PDF, video, Office xem ngay trong khung chi tiết", async () => {
  const ipc = fakeIpc(["a.pdf", "b.mp4", "c.docx"]);
  ipc.officeText = async () => "Nội dung tài liệu";
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.pdf");
  fireEvent.click(rowOf("a\\.pdf"));
  await waitFor(() => expect(screen.getByTitle("Xem PDF").getAttribute("src")).toBe("http://sfe-file.localhost/1/0"));
  fireEvent.click(rowOf("b\\.mp4"));
  expect(document.querySelector("video")?.getAttribute("src")).toBe("http://sfe-file.localhost/1/1");
  fireEvent.click(rowOf("c\\.docx"));
  expect(await screen.findByText("Nội dung tài liệu")).toBeTruthy();
});

it("sửa thẻ và xếp hạng; ẩn khung chi tiết thì nhớ", async () => {
  const ipc = fakeIpc(["a.jpg"]);
  ipc.itemProps = async () => ({ title: "", tags: "", stars: 0, comment: "" });
  const save = vi.spyOn(ipc, "setItemProps");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.jpg");
  fireEvent.click(rowOf("a\\.jpg"));
  fireEvent.click(await screen.findByRole("button", { name: "4 sao", hidden: true }));
  fireEvent.change(screen.getByLabelText("Thẻ (cách nhau bằng ;)"), { target: { value: "hè" } });
  fireEvent.click(screen.getByRole("button", { name: "Lưu thuộc tính", hidden: true }));
  expect(save).toHaveBeenCalledWith(1, 0, { title: "", tags: "hè", stars: 4, comment: "" });
  fireEvent.click(screen.getByRole("button", { name: "Ẩn chi tiết" }));
  await waitFor(() => expect(screen.queryByRole("complementary", { name: "Chi tiết" })).toBeNull());
  expect(JSON.parse(localStorage.getItem("sfe.prefs")!).details).toBe(false);
  fireEvent.keyDown(document.body, { key: "P", altKey: true, shiftKey: true });
  expect(screen.getByRole("complementary", { name: "Chi tiết" })).toBeTruthy();
});
