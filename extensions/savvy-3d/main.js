import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { loadWords } from "/_sdk/words.js";
import {
  Box3, DirectionalLight, Group, GLTFLoader, HemisphereLight, Mesh, MeshStandardMaterial, OBJLoader, OrbitControls, PerspectiveCamera, Scene, STLLoader, Vector3, WebGLRenderer,
} from "./vendor/three.js";

// The GLB loader uses `fetch` for images if available, but the sandbox frame blocks `fetch`.
// Without it, the loader uses <img>.
globalThis.createImageBitmap = undefined;

const plain = new MeshStandardMaterial({ roughness: 0.75, metalness: 0.05, side: 2 });
let redraw = () => {};

const readers = {
  stl(buffer) {
    const geometry = new STLLoader().parse(buffer);
    // Many tools write zero face normals, so always recompute them from the vertices.
    geometry.computeVertexNormals();
    const mesh = new Mesh(geometry, plain);
    // 3D printers use the Z axis as up.
    mesh.rotation.x = -Math.PI / 2;
    return mesh;
  },
  obj(buffer) {
    const model = new OBJLoader().parse(new TextDecoder().decode(buffer));
    // Colors live in a separate .mtl file, which cannot be read from here.
    model.traverse((part) => part.isMesh && (part.material = plain));
    return model;
  },
  async glb(buffer) {
    try {
      const { scene } = await new GLTFLoader().parseAsync(buffer, "");
      // Metals only reflect their surroundings, and with nothing to reflect here they look nearly black.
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
    const say = await loadWords("savvy-3d", ctx.lang);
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
    canvas.ariaLabel = canvas.title = say("turn");
    main.append(canvas);

    // Move the model's center to the origin so it rotates around itself.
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

    // Only redraw when something changes, so an idle model uses no power.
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
      // Widen the field of view when the frame is narrower than tall so the model does not clip at the
      // sides.
      camera.fov = camera.aspect >= 1 ? 40 : (2 * Math.atan(Math.tan((20 * Math.PI) / 180) / camera.aspect) * 180) / Math.PI;
      camera.updateProjectionMatrix();
      redraw();
    }).observe(main);

    accent(ctx.theme);
    const number = (value) => value.toLocaleString(ctx.lang, { maximumSignificantDigits: 4 });
    const [x, y, z] = file.ext.toLowerCase() === "stl" ? [size.x, size.z, size.y] : [size.x, size.y, size.z];
    note.textContent = say("info", [x, y, z].map(number).join(" × "), count.toLocaleString(ctx.lang));
    // Textures inside a GLB may finish loading after the first render.
    for (const wait of [200, 1000]) setTimeout(redraw, wait);
  },
  theme(theme) {
    accent(theme);
    redraw();
  },
});
