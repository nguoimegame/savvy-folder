import { sfeViewer } from "/_sdk/sfe-viewer.js";
import {
  Box3, DirectionalLight, Group, GLTFLoader, HemisphereLight, Mesh, MeshStandardMaterial, OBJLoader, OrbitControls, PerspectiveCamera, Scene, STLLoader, Vector3, WebGLRenderer,
} from "./vendor/three.js";

// Bộ đọc GLB dùng `fetch` để lấy ảnh nếu có hàm này, mà khung cách ly chặn `fetch`. Không có thì nó dùng <img>.
globalThis.createImageBitmap = undefined;

const words = {
  vi: { info: (size, n) => `Kích thước ${size} · ${n} tam giác`, turn: "Mô hình 3D. Kéo để xoay, lăn chuột để phóng." },
  en: { info: (size, n) => `Size ${size} · ${n} triangles`, turn: "3D model. Drag to rotate, scroll to zoom." },
};
const plain = new MeshStandardMaterial({ roughness: 0.75, metalness: 0.05, side: 2 });
let redraw = () => {};

const readers = {
  stl(buffer) {
    const geometry = new STLLoader().parse(buffer);
    // Nhiều phần mềm ghi hướng mặt bằng 0, nên luôn tính lại từ các đỉnh.
    geometry.computeVertexNormals();
    const mesh = new Mesh(geometry, plain);
    // Máy in 3D lấy trục Z làm chiều cao.
    mesh.rotation.x = -Math.PI / 2;
    return mesh;
  },
  obj(buffer) {
    const model = new OBJLoader().parse(new TextDecoder().decode(buffer));
    // Màu nằm ở file .mtl riêng, không đọc được từ đây.
    model.traverse((part) => part.isMesh && (part.material = plain));
    return model;
  },
  async glb(buffer) {
    try {
      const { scene } = await new GLTFLoader().parseAsync(buffer, "");
      // Kim loại chỉ phản chiếu xung quanh, mà ở đây không có gì để phản chiếu nên sẽ gần như đen.
      scene.traverse((part) => {
        for (const material of [part.material ?? []].flat()) if (material.metalness > 0.2) material.metalness = 0.2;
      });
      return scene;
    } catch (error) {
      if (/DRACO|meshopt|KTX2/i.test(error?.message)) throw new Error("Mô hình này dùng kiểu nén chưa hỗ trợ.");
      throw new Error("Không đọc được mô hình này.");
    }
  },
};

function triangles(model) {
  let count = 0;
  model.traverse((part) => {
    if (part.isMesh) count += (part.geometry.index ?? part.geometry.attributes.position)?.count / 3 || 0;
  });
  return Math.floor(count);
}

const accent = (theme) => plain.color.set(theme.tokens.acc ?? "#888888");

sfeViewer({
  async open(file, ctx) {
    const say = words[ctx.lang] ?? words.vi;
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Mô hình quá lớn để xem.");
    let model;
    try {
      model = await readers[file.ext.toLowerCase()](bytes.buffer);
    } catch (error) {
      throw /^(Mô|Không)/.test(error?.message) ? error : new Error("Không đọc được mô hình này.");
    }
    const count = triangles(model);
    model.updateMatrixWorld(true);
    const box = new Box3().setFromObject(model);
    const size = box.getSize(new Vector3());
    const reach = size.length() / 2;
    if (!count || !Number.isFinite(reach) || reach === 0) throw new Error("Không đọc được mô hình này.");

    let renderer;
    try {
      renderer = new WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      throw new Error("Máy này không vẽ được hình 3D.");
    }
    const [main, note] = [document.querySelector("main"), document.querySelector("p")];
    const { domElement: canvas } = renderer;
    canvas.tabIndex = 0;
    canvas.role = "img";
    canvas.ariaLabel = canvas.title = say.turn;
    main.append(canvas);

    // Đưa tâm mô hình về gốc tọa độ, để nó xoay quanh chính nó.
    const holder = new Group();
    model.position.sub(box.getCenter(new Vector3()));
    holder.add(model);
    const scene = new Scene();
    const camera = new PerspectiveCamera(40, 1, reach / 100, reach * 100);
    const lamp = new DirectionalLight(0xffffff, 2);
    lamp.position.set(0.5, 1, 1);
    camera.add(lamp);
    scene.add(holder, camera, new HemisphereLight(0xffffff, 0x667788, 1.6));
    camera.position.set(0.9, 0.7, 1.4).setLength((reach / Math.sin((20 * Math.PI) / 180)) * 1.05);

    // Chỉ vẽ khi có gì đổi, nên mô hình đứng yên thì không tốn điện.
    let waiting = false;
    redraw = () => {
      if (waiting) return;
      waiting = true;
      requestAnimationFrame(() => {
        waiting = false;
        renderer.render(scene, camera);
      });
    };
    const controls = new OrbitControls(camera, canvas);
    controls.listenToKeyEvents(canvas);
    controls.addEventListener("change", () => redraw());
    controls.update();
    new ResizeObserver(() => {
      const [width, height] = [main.clientWidth, main.clientHeight];
      if (!width || !height) return;
      renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
      renderer.setSize(width, height);
      camera.aspect = width / height;
      // Khung hẹp hơn cao thì mở góc nhìn, để mô hình không tràn hai bên.
      camera.fov = camera.aspect >= 1 ? 40 : (2 * Math.atan(Math.tan((20 * Math.PI) / 180) / camera.aspect) * 180) / Math.PI;
      camera.updateProjectionMatrix();
      redraw();
    }).observe(main);

    accent(ctx.theme);
    const number = (value) => value.toLocaleString(ctx.lang, { maximumSignificantDigits: 4 });
    const [x, y, z] = file.ext.toLowerCase() === "stl" ? [size.x, size.z, size.y] : [size.x, size.y, size.z];
    note.textContent = say.info([x, y, z].map(number).join(" × "), count.toLocaleString(ctx.lang));
    // Ảnh bề mặt trong GLB có thể nạp xong sau lần vẽ đầu.
    for (const wait of [200, 1000]) setTimeout(redraw, wait);
  },
  theme(theme) {
    accent(theme);
    redraw();
  },
});
