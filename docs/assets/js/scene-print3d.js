/* Home hero, direction 03 "Print" — a real 3D relief of the dot screen.
 *
 * The 2D dot field grew a third axis: a few hundred ink pins stand on a tilted
 * plane, fading out at the rim so the cluster floats on the paper instead of
 * ending in a rectangle. Printed plates and one vermilion ring hover over it.
 * The pointer presses the field, scroll tilts it away, and the palette stays
 * paper/ink so the CSS ground still reads as stock.
 */
import { THREE, createStage } from "./three-utils.js";

const host = document.querySelector('[data-scene="print3d"]');

if (host) {
  createStage(host, ({ scene, reduced }) => {
    const PAPER = 0xefe7d9;
    const INK = 0x221e16;
    const POP = 0xf03a0f;

    scene.fog = new THREE.Fog(PAPER, 13, 30);

    /* ---------- light ---------- */
    scene.add(new THREE.HemisphereLight(0xfff6e6, 0x9a917e, 1.3));

    const key = new THREE.DirectionalLight(0xfff1d8, 2.2);
    key.position.set(4.5, 8, 6);
    scene.add(key);

    const rim = new THREE.DirectionalLight(POP, 0.6);
    rim.position.set(-7, 3, 2);
    scene.add(rim);

    /* ---------- the field ---------- */
    const COLS = 30;
    const ROWS = 16;
    const GAP = 0.4;
    const HALF_W = ((COLS - 1) * GAP) / 2;
    const HALF_D = ((ROWS - 1) * GAP) / 2;

    const pins = new THREE.InstancedMesh(
      new THREE.CylinderGeometry(0.5, 0.5, 1, 10).translate(0, 0.5, 0),
      new THREE.MeshStandardMaterial({ roughness: 0.6, metalness: 0.05 }),
      COLS * ROWS
    );
    pins.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    pins.frustumCulled = false;

    const base = new Float32Array(COLS * ROWS * 2);
    const seeds = new Float32Array(COLS * ROWS);
    const colour = new THREE.Color();
    const ink = new THREE.Color(INK);
    const pop = new THREE.Color(POP);

    let i = 0;
    for (let z = 0; z < ROWS; z += 1) {
      for (let x = 0; x < COLS; x += 1) {
        base[i * 2] = -HALF_W + x * GAP;
        base[i * 2 + 1] = -HALF_D + z * GAP;
        seeds[i] = Math.random();
        // A sparse vermilion sprinkle, fixed per visit so it never strobes.
        colour.copy(seeds[i] > 0.955 || (x * 7 + z * 3) % 71 === 0 ? pop : ink);
        pins.setColorAt(i, colour);
        i += 1;
      }
    }

    const field = new THREE.Group();
    field.rotation.x = 0.85;
    field.position.set(0.3, 2.9, -5);
    field.add(pins);
    scene.add(field);

    // Dots die out before the plane's edge; that soft rim is what makes the
    // cluster read as a floating object rather than a floating slab.
    const smoothstep = (a, b, v) => {
      const t = Math.min(1, Math.max(0, (v - a) / (b - a)));
      return t * t * (3 - 2 * t);
    };

    /* ---------- floating print plates ---------- */
    function plateShape(w, h, r) {
      const s = new THREE.Shape();
      s.moveTo(-w / 2 + r, -h / 2);
      s.lineTo(w / 2 - r, -h / 2);
      s.quadraticCurveTo(w / 2, -h / 2, w / 2, -h / 2 + r);
      s.lineTo(w / 2, h / 2 - r);
      s.quadraticCurveTo(w / 2, h / 2, w / 2 - r, h / 2);
      s.lineTo(-w / 2 + r, h / 2);
      s.quadraticCurveTo(-w / 2, h / 2, -w / 2, h / 2 - r);
      s.lineTo(-w / 2, -h / 2 + r);
      s.quadraticCurveTo(-w / 2, -h / 2, -w / 2 + r, -h / 2);
      return s;
    }

    const paperMat = new THREE.MeshStandardMaterial({ color: 0xf8f2e7, roughness: 0.92, metalness: 0 });
    const edgeMat = new THREE.LineBasicMaterial({ color: POP, transparent: true, opacity: 0.5 });
    const inkLineMat = new THREE.MeshBasicMaterial({ color: 0x3b3527, transparent: true, opacity: 0.34 });
    const popLineMat = new THREE.MeshBasicMaterial({ color: POP, transparent: true, opacity: 0.9 });

    function addRule(group, w, y, material, thickness) {
      const rule = new THREE.Mesh(new THREE.PlaneGeometry(w, thickness), material);
      rule.position.set(0, y, 0.045);
      group.add(rule);
    }

    const floaters = new THREE.Group();
    floaters.position.z = -3.2;
    scene.add(floaters);

    const plates = [
      { w: 2.0, h: 1.3, x: -3.3, y: 2.2, rz: -0.08, ry: 0.42, rx: -0.12 },
      { w: 1.2, h: 0.82, x: -1.2, y: 3.3, rz: 0.1, ry: -0.35, rx: 0.16 },
      { w: 1.7, h: 1.1, x: 2.1, y: 2.2, rz: 0.05, ry: 0.3, rx: -0.05 },
      { w: 0.95, h: 0.95, x: 4.0, y: 2.85, rz: -0.14, ry: -0.55, rx: 0.1 },
    ].map((spec, index) => {
      const geo = new THREE.ExtrudeGeometry(plateShape(spec.w, spec.h, 0.14), {
        depth: 0.07,
        bevelEnabled: false,
        curveSegments: 8,
      });
      geo.center();

      const group = new THREE.Group();
      group.add(new THREE.Mesh(geo, paperMat));
      group.add(new THREE.LineSegments(new THREE.EdgesGeometry(geo, 28), edgeMat));

      const left = -spec.w * 0.28;
      const len = spec.w * 0.46;
      addRule(group, len, spec.h * 0.22, inkLineMat, 0.035);
      addRule(group, len * 0.8, spec.h * 0.08, inkLineMat, 0.035);
      const accent = new THREE.Mesh(
        new THREE.PlaneGeometry(spec.w * 0.16, 0.09),
        popLineMat
      );
      accent.position.set(left, -spec.h * 0.2, 0.045);
      group.add(accent);

      group.position.set(spec.x, spec.y, index * -0.12);
      group.rotation.set(spec.rx, spec.ry, spec.rz);
      group.userData = { baseY: spec.y, baseRy: spec.ry, phase: index * 1.7, spec };
      floaters.add(group);
      return group;
    });

    /* ---------- the vermilion ring ---------- */
    const ring = new THREE.Mesh(
      new THREE.TorusGeometry(0.95, 0.085, 22, 90),
      new THREE.MeshStandardMaterial({ color: POP, roughness: 0.36, metalness: 0.1 })
    );
    ring.position.set(3.5, 3.15, -4.6);
    ring.rotation.set(0.32, 0.1, 0);
    scene.add(ring);

    /* ---------- motion ---------- */
    const matrix = new THREE.Matrix4();
    const quat = new THREE.Quaternion();
    const pos = new THREE.Vector3();
    const scale = new THREE.Vector3();
    let intro = reduced ? 1 : 0;

    return {
      update(t, dt, pointer, scroll) {
        intro = Math.min(1, intro + dt);
        const ease = 1 - Math.pow(1 - intro, 3);
        // The pointer lives in -1..1; map it onto the field's own units.
        const hitX = pointer.x * HALF_W;
        const hitZ = pointer.y * HALF_D;

        for (let n = 0; n < seeds.length; n += 1) {
          const x = base[n * 2];
          const z = base[n * 2 + 1];
          const nx = x / HALF_W;
          const nz = z / HALF_D;
          const edge = 1 - smoothstep(0.5, 1, Math.sqrt(nx * nx + nz * nz));

          if (edge < 0.02) {
            scale.set(0.001, 0.001, 0.001);
            pos.set(x, 0, z);
            matrix.compose(pos, quat, scale);
            pins.setMatrixAt(n, matrix);
            continue;
          }

          const wave =
            Math.sin(x * 0.75 + t * 0.85) * Math.cos(z * 0.9 - t * 0.62) * 0.5 +
            Math.sin((x + z) * 0.46 - t * 1.1) * 0.32;

          const dx = x - hitX;
          const dz = z - hitZ;
          const press = Math.max(0, 1 - Math.sqrt(dx * dx + dz * dz) / 2.2);

          const h = (0.16 + Math.max(0, wave + 0.6) * 0.55 + press * 0.85) * ease * edge;
          const r = (0.34 + press * 0.3) * Math.min(1, edge * 1.6);

          pos.set(x, 0, z);
          scale.set(r, Math.max(0.001, h), r);
          matrix.compose(pos, quat, scale);
          pins.setMatrixAt(n, matrix);
        }
        pins.instanceMatrix.needsUpdate = true;

        field.rotation.z = pointer.x * 0.03;
        field.rotation.x = 0.85 + pointer.y * 0.05 + scroll * 0.16;
        field.position.y = 2.9 + scroll * 0.4;

        floaters.rotation.y = pointer.x * 0.1;
        floaters.rotation.x = pointer.y * 0.07;
        floaters.position.z = -3.2 + scroll * 2.6;
        floaters.position.y = -scroll * 0.5;

        plates.forEach((plate) => {
          const d = plate.userData;
          plate.position.y = d.baseY + Math.sin(t * 0.55 + d.phase) * 0.1 - (1 - ease) * 0.8;
          plate.rotation.y = d.baseRy + Math.sin(t * 0.33 + d.phase) * 0.1;
          plate.rotation.z = d.spec.rz + Math.sin(t * 0.27 + d.phase * 1.3) * 0.03;
        });

        ring.rotation.y = t * 0.28;
        ring.rotation.z = 0.1 + Math.sin(t * 0.4) * 0.14;
        ring.position.y = 3.15 + Math.sin(t * 0.6) * 0.1;
      },
    };
  }, { cameraZ: 9, dpr: 1.75, maxFps: 60 });
}
