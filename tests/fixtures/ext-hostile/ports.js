// window.name của iframe con mang theo địa chỉ máy chủ đếm.
const { host, ports } = JSON.parse(window.name);
window.ports = { url: (name) => "http://" + host + ":" + ports[name] + "/" + name };
