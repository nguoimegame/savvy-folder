// The child iframe's window.name carries the counter server address.
const { host, ports } = JSON.parse(window.name);
window.ports = { url: (name) => "http://" + host + ":" + ports[name] + "/" + name };
