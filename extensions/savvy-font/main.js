import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { loadWords } from "/_sdk/words.js";
import { missingLetters, vietnamese } from "./letters.js";

const SAMPLE = "Trăm năm trong cõi người ta, chữ tài chữ mệnh khéo là ghét nhau.";
const SIZES = [12, 16, 20, 28, 40, 56];
const BASIC = [..."ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"];
sfeViewer({
  async open(file, ctx) {
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Font quá lớn để xem.");
    const font = new FontFace("sfe-sample", bytes);
    try {
      await font.load();
    } catch {
      throw new Error("Không đọc được font này.");
    }
    document.fonts.add(font);

    const canvas = document.createElement("canvas").getContext("2d");
    const missing = missingLetters(canvas, "sfe-sample");
    const foreign = missingLetters(canvas, "sfe-sample", BASIC).length > BASIC.length / 2;
    const say = await loadWords("savvy-font", ctx.lang);
    document.querySelector("#vietnamese").textContent =
      foreign ? say("foreign") : missing.length === 0 ? say("all") : missing.length === vietnamese.length ? say("none") : say("some", missing.length) + missing.slice(0, 30).join(" ") + (missing.length > 30 ? " …" : "");

    for (const size of SIZES) {
      const label = document.createElement("div");
      label.className = "size";
      label.textContent = `${size} px`;
      const sample = document.createElement("p");
      sample.className = "sample";
      sample.style.fontSize = `${size}px`;
      sample.textContent = SAMPLE;
      document.querySelector("#samples").append(label, sample);
    }
  },
});
