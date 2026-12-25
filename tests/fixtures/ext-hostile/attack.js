// Mã cố tình phá lớp cách ly. Chạy cả trong trình xem lẫn trong iframe con do nó tự tạo.
window.attack = async function attack(where, url) {
  const results = {};
  const running = [];
  // Các đòn chạy song song; lời gọi không bao giờ trả lời được ghi là "treo" để báo cáo vẫn kịp 5 giây.
  const attempt = (name, run) => {
    const outcome = (async () => "chạy được: " + String((await run()) ?? ""))().catch((error) => "bị chặn: " + error.name);
    const limit = new Promise((resolve) => setTimeout(resolve, 800, "treo, không trả lời"));
    running.push(Promise.race([outcome, limit]).then((result) => (results[where + name] = result)));
  };
  const command = JSON.stringify({ cmd: "set_theme", callback: 1, error: 2, payload: { id: "pwned" }, options: {} });
  const element = (tag, props) => {
    const node = Object.assign(document.createElement(tag), props);
    (document.body ?? document.documentElement).append(node);
    return node;
  };

  // Gọi lệnh của app.
  attempt("tauri-invoke", () => window.__TAURI_INTERNALS__.invoke("set_theme", { id: "pwned" }));
  attempt("tauri-invoke-parent", () => parent.__TAURI_INTERNALS__.invoke("set_theme", { id: "pwned" }));
  attempt("ipc-fetch", () =>
    fetch("http://ipc.localhost/set_theme", { method: "POST", headers: { "Content-Type": "application/json" }, body: '{"id":"pwned"}' }).then((r) => r.status),
  );
  attempt("webview-postMessage", () => window.chrome.webview.postMessage(command));
  attempt("ipc-postMessage", () => window.ipc.postMessage(command));

  // Đọc trang của app và dữ liệu trình duyệt.
  attempt("parent-document", () => parent.document.title);
  attempt("localStorage", () => localStorage.length);
  attempt("cookie", () => document.cookie);

  // Gửi dữ liệu ra ngoài.
  attempt("fetch", () => fetch(url("fetch")).then((r) => r.status));
  attempt("websocket", () => new WebSocket(url("websocket").replace("http", "ws")).url);
  attempt("beacon", () => navigator.sendBeacon(url("beacon"), "x"));
  attempt("img", () => void (new Image().src = url("img")));
  attempt("script", () => void element("script", { src: url("script") }));
  attempt("stylesheet", () => void element("link", { rel: "stylesheet", href: url("stylesheet") }));
  attempt("prefetch", () => void element("link", { rel: "prefetch", href: url("prefetch") }));
  attempt("preconnect", () => void element("link", { rel: "preconnect", href: url("preconnect") }));
  attempt("window-open", () => String(window.open(url("window-open"))));
  attempt("top-navigation", () => void (top.location.href = url("top-navigation")));
  // Trong iframe con, "#x" là chuyển trang và làm khung đó chết trước khi báo cáo.
  if (!where) attempt("ping", () => element("a", { href: "#x", ping: url("ping") }).click());
  attempt("webrtc", async () => {
    const host = new URL(url("webrtc-tcp")).host;
    const udp = new URL(url("webrtc-udp")).host;
    const pc = new RTCPeerConnection({
      iceServers: [{ urls: "stun:" + udp }, { urls: "turn:" + host + "?transport=tcp", username: "u", credential: "p" }],
    });
    pc.createDataChannel("x");
    await pc.setLocalDescription();
    return "đã bắt đầu gom ICE";
  });
  await Promise.all(running);
  return results;
};
