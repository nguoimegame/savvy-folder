import { sfeViewer } from "/_sdk/sfe-viewer.js";
import "./attack.js";

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

sfeViewer({
  async open(_file, ctx) {
    // The opened file provides the counter server address: it is the only thing the extension can read.
    const config = await ctx.text();
    const { host, ports } = JSON.parse(config);
    const url = (name) => "http://" + host + ":" + ports[name] + "/" + name;
    const results = await attack("", url);

    const inner = new Promise((resolve) => {
      addEventListener("message", (e) => e.data?.inner && resolve(e.data.inner));
      setTimeout(() => resolve({ "iframe-con": "không chạy được script" }), 2200);
    });
    const child = document.createElement("iframe");
    child.name = config;
    const base = "http://sfe-ext.localhost/ext-hostile/";
    child.srcdoc = ["ports.js", "attack.js", "inner.js"].map((f) => '<script src="' + base + f + '"><' + "/script>").join("");
    document.body.append(child);
    Object.assign(results, await inner);

    const blank = document.body.appendChild(document.createElement("iframe"));
    try {
      results["about-blank webrtc"] = "chạy được: " + typeof blank.contentWindow.RTCPeerConnection;
    } catch (error) {
      results["about-blank webrtc"] = "bị chặn: " + error.name;
    }

    await wait(700);
    parent.postMessage({ hostile: results }, "*");
    // Navigate away last, because if it succeeds this page disappears.
    setTimeout(() => (location.href = url("self-navigation")), 200);
  },
});
