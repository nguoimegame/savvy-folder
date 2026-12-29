import { sfeViewer } from "/_sdk/sfe-viewer.js";

/** Nhiều điểm hơn thì bộ nhớ cần tới quá lớn. */
const MOST = 100_000_000;
const words = {
  vi: { wait: "Đang giải mã ảnh…", bad: "Không giải mã được ảnh này.", big: "Ảnh quá lớn để xem.", back: "Trang trước", next: "Trang sau" },
  en: { wait: "Decoding image…", bad: "This image cannot be decoded.", big: "Image is too large to preview.", back: "Previous page", next: "Next page" },
};

/** Kiểu nén TIFF mà utif2 giải được. Kiểu khác thì nó trả về ảnh đen mà không báo lỗi. */
const TIFF_PACKED = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 32767, 32773, 32809, 32946, 34316, 34676, 34713, 34892]);
/** Màu kiểu Lab: utif2 trả về ảnh trong suốt mà không báo lỗi. */
const TIFF_LAB = new Set([8, 9, 10]);

/** Mỗi bộ đọc trả về số trang và hàm vẽ một trang: `{ width, height, data }` dạng RGBA. */
const readers = {
  async heic(bytes) {
    const heif = (await import("./vendor/libheif.js")).default();
    const images = new heif.HeifDecoder().decode(bytes);
    const image = images.find((i) => i.is_primary()) ?? images[0];
    if (!image) throw new Error("bad");
    return {
      pages: 1,
      page() {
        const [width, height] = [image.get_width(), image.get_height()];
        if (width * height > MOST) throw new Error("big");
        const into = { width, height, data: new Uint8ClampedArray(width * height * 4) };
        return new Promise((resolve, reject) => image.display(into, (done) => (done ? resolve(done) : reject(new Error("bad")))));
      },
    };
  },
  async tiff(bytes) {
    const utif = (await import("./vendor/utif.js")).default;
    // Trang thu nhỏ (t254 = 1) không phải là một trang của tài liệu.
    const all = utif.decode(bytes.buffer).filter((d) => d.t256 && d.t257);
    const full = all.filter((d) => !((d.t254?.[0] ?? 0) & 1));
    const list = full.length ? full : all;
    if (!list.length) throw new Error("bad");
    return {
      pages: list.length,
      page(n) {
        const image = list[n];
        if (image.t256[0] * image.t257[0] > MOST) throw new Error("big");
        if (!TIFF_PACKED.has(image.t259?.[0] ?? 1) || TIFF_LAB.has(image.t262?.[0])) throw new Error("bad");
        utif.decodeImage(bytes.buffer, image);
        const data = new Uint8ClampedArray(utif.toRGBA8(image).buffer);
        // Không giữ các trang đã xem, để tài liệu nhiều trang không chiếm hết bộ nhớ.
        delete image.data;
        return { width: image.width, height: image.height, data, turn: { 3: 180, 6: 90, 8: 270 }[image.t274?.[0]] };
      },
    };
  },
  async psd(bytes) {
    const { readPsd } = await import("./psd.js");
    return { pages: 1, page: () => readPsd(bytes) };
  },
};
const kinds = { heic: "heic", heif: "heic", tif: "tiff", tiff: "tiff", psd: "psd", psb: "psd" };

function draw({ width, height, data, turn = 0 }) {
  const flat = new OffscreenCanvas(width, height);
  flat.getContext("2d").putImageData(new ImageData(data, width, height), 0, 0);
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = turn % 180 ? [height, width] : [width, height];
  const context = canvas.getContext("2d");
  context.translate(canvas.width / 2, canvas.height / 2);
  context.rotate((turn * Math.PI) / 180);
  context.drawImage(flat, -width / 2, -height / 2);
  return canvas;
}

sfeViewer({
  async open(file, ctx) {
    const say = words[ctx.lang] ?? words.vi;
    const [main, status, nav, back, next, count] = ["main", "p", "nav", "#back", "#next", "nav span"].map((s) => document.querySelector(s));
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Ảnh quá lớn để xem.");
    status.textContent = say.wait;

    const fail = (error) => {
      // Câu báo của bộ đọc PSD viết bằng tiếng Việt; bản tiếng Anh dùng câu chung.
      status.textContent = say[error?.message] ?? (ctx.lang === "vi" && /^(Chưa|File)/.test(error?.message) ? error.message : say.bad);
      main.replaceChildren(status);
    };
    let source;
    let at = 0;
    async function show(n) {
      at = n;
      back.disabled = n === 0;
      next.disabled = n === source.pages - 1;
      count.textContent = `${n + 1} / ${source.pages}`;
      try {
        const canvas = draw(await source.page(n));
        canvas.role = "img";
        canvas.ariaLabel = file.name;
        main.replaceChildren(canvas);
      } catch (error) {
        fail(error);
      }
    }
    for (const [button, label, step] of [[back, say.back, -1], [next, say.next, 1]]) {
      button.title = button.ariaLabel = label;
      button.addEventListener("click", () => show(at + step));
    }
    // Ảnh điện thoại đời mới giải mã có thể quá 5 giây, nên báo đã mở rồi mới giải mã.
    setTimeout(async () => {
      try {
        source = await readers[kinds[file.ext.toLowerCase()]](bytes);
        nav.hidden = source.pages < 2;
        await show(0);
      } catch (error) {
        fail(error);
      }
    }, 30);
  },
});
