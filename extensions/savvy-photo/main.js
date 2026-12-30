import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { loadWords } from "/_sdk/words.js";

/** More pixels than this would require too much memory. */
const MOST = 100_000_000;
/** TIFF compressions utif2 can decode. For others it returns a black image without error. */
const TIFF_PACKED = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 32767, 32773, 32809, 32946, 34316, 34676, 34713, 34892]);
/** Lab color space: utif2 returns a transparent image without error. */
const TIFF_LAB = new Set([8, 9, 10]);

/** Each decoder returns a page count and a page renderer: RGBA `{ width, height, data }`. */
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
    // A thumbnail page (t254 = 1) is not a document page.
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
        // Do not retain viewed pages so multi-page documents do not exhaust memory.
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
    const say = await loadWords("savvy-photo", ctx.lang);
    const [main, status, nav, back, next, count] = ["main", "p", "nav", "#back", "#next", "nav span"].map((s) => document.querySelector(s));
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Ảnh quá lớn để xem.");
    status.textContent = say("wait");

    const fail = (error) => {
      // PSD decoder error messages are in Vietnamese; the English UI uses a generic message.
      status.textContent = say(error?.message) ?? (ctx.lang === "vi" && /^(Chưa|File)/.test(error?.message) ? error.message : say("bad"));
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
    for (const [button, label, step] of [[back, say("back"), -1], [next, say("next"), 1]]) {
      button.title = button.ariaLabel = label;
      button.addEventListener("click", () => show(at + step));
    }
    // Modern phone photos can take over 5 seconds to decode, so report opened before decoding.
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
