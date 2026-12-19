import { Suspense, useLayoutEffect, useMemo, useRef } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import * as THREE from "three";

/* 02b — Catalog crates.
 *
 * Two paper-wrapped boxes (Majra 01, DroidCrate 02) float over the vermilion
 * catalog. Each gets a CanvasTexture label printed in the Print palette, ink
 * edge lines so the edges read flat, and a gentle bob. The pointer tilts the
 * pair; reduced motion paints one static pose and demands no frames. Purely
 * decorative: aria-hidden, no fallback needed when WebGL is missing. */

const damp = (current, target, lambda, dt) => current + (target - current) * (1 - Math.exp(-lambda * dt));

const CRATES = [
  {
    num: "01",
    name: "MAJRA",
    accent: "#f03a0f",
    base: [-1.02, 0.1, 0],
    rot: [0.14, 0.44, 0.05],
    size: [1.44, 1.88, 0.42],
    phase: 0,
  },
  {
    num: "02",
    name: "DROIDCRATE",
    accent: "#b82806",
    base: [1.02, -0.1, 0.3],
    rot: [0.1, -0.46, -0.06],
    size: [1.44, 1.88, 0.42],
    phase: 2.1,
  },
];

function paintLabel(canvas, num, name, accent) {
  const g = canvas.getContext("2d");
  if (!g) return;
  g.fillStyle = "#efe7d9";
  g.fillRect(0, 0, 512, 512);
  g.strokeStyle = "#16140e";
  g.lineWidth = 14;
  g.strokeRect(26, 26, 460, 460);
  g.fillStyle = "#16140e";
  g.font = '900 232px "Archivo", "Arial Narrow", Arial, sans-serif';
  g.textBaseline = "top";
  g.fillText(num, 46, 46);
  g.fillStyle = accent;
  g.fillRect(46, 316, 420, 20);
  g.fillStyle = "#16140e";
  g.font = '800 60px "Archivo", "Arial Narrow", Arial, sans-serif';
  g.fillText(name, 46, 356);
  g.fillStyle = "#5f5a4b";
  g.font = '500 24px "Roboto Mono", ui-monospace, monospace';
  g.fillText("ASRAAB · PAPER EDITION", 46, 446);
}

function makeLabel(num, name, accent) {
  const canvas = document.createElement("canvas");
  canvas.width = 512;
  canvas.height = 512;
  paintLabel(canvas, num, name, accent);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  if (document.fonts && document.fonts.ready) {
    document.fonts.ready.then(() => {
      paintLabel(canvas, num, name, accent);
      texture.needsUpdate = true;
    });
  }
  return texture;
}

function StudioEnvironment() {
  const gl = useThree((state) => state.gl);
  const scene = useThree((state) => state.scene);
  const invalidate = useThree((state) => state.invalidate);
  useLayoutEffect(() => {
    const pmrem = new THREE.PMREMGenerator(gl);
    const env = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
    scene.environment = env;
    scene.environmentIntensity = 0.5;
    pmrem.dispose();
    invalidate();
    return () => {
      scene.environment = null;
      env.dispose();
    };
  }, [gl, scene, invalidate]);
  return null;
}

function Crates({ pointer, reduced }) {
  const group = useRef(null);
  const meshes = useRef([]);
  const tilt = useRef({ x: 0, y: 0 });
  const { invalidate } = useThree();

  const parts = useMemo(
    () =>
      CRATES.map((crate) => {
        const geo = new THREE.BoxGeometry(...crate.size);
        const edges = new THREE.EdgesGeometry(geo);
        const label = makeLabel(crate.num, crate.name, crate.accent);
        const paper = new THREE.MeshStandardMaterial({ color: "#e5dbc8", roughness: 0.86, metalness: 0 });
        const front = new THREE.MeshStandardMaterial({ map: label, roughness: 0.8, metalness: 0 });
        const ink = new THREE.LineBasicMaterial({ color: "#16140e" });
        return { geo, edges, label, ink, materials: [paper, paper, paper, paper, front, paper] };
      }),
    []
  );

  useLayoutEffect(
    () => () => {
      parts.forEach((p) => {
        p.geo.dispose();
        p.edges.dispose();
        p.label.dispose();
        p.ink.dispose();
        p.materials.forEach((m) => m.dispose());
      });
    },
    [parts]
  );

  const pose = (mesh, i, t, px, py) => {
    const c = CRATES[i];
    if (!mesh) return;
    mesh.position.set(c.base[0] * 0.92, c.base[1] + Math.sin(t * 0.7 + c.phase) * 0.065, c.base[2]);
    mesh.rotation.set(
      c.rot[0] + Math.sin(t * 0.5 + c.phase * 1.3) * 0.035 - py * 0.16,
      c.rot[1] + Math.sin(t * 0.42 + c.phase) * 0.14 + px * 0.26,
      c.rot[2] + Math.sin(t * 0.36 + c.phase) * 0.02
    );
  };

  useLayoutEffect(() => {
    if (!reduced) return;
    meshes.current.forEach((mesh, i) => pose(mesh, i, 0, 0, 0));
    invalidate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [reduced, invalidate]);

  useFrame((state, delta) => {
    if (reduced) return;
    const dt = Math.min(delta, 0.05);
    if (dt <= 0) return;
    const tx = pointer.current.on ? pointer.current.x : 0;
    const ty = pointer.current.on ? pointer.current.y : 0;
    tilt.current.x = damp(tilt.current.x, tx, 4, dt);
    tilt.current.y = damp(tilt.current.y, ty, 4, dt);
    const t = state.clock.elapsedTime;
    meshes.current.forEach((mesh, i) => pose(mesh, i, t, tilt.current.x, tilt.current.y));
    if (group.current) group.current.rotation.y = tilt.current.x * 0.1;
  });

  return (
    <group ref={group}>
      {parts.map((part, i) => (
        <group
          key={i}
          ref={(node) => {
            meshes.current[i] = node;
          }}
        >
          <Suspense fallback={null}>
            <mesh geometry={part.geo} material={part.materials} />
            <lineSegments geometry={part.edges} material={part.ink} />
          </Suspense>
        </group>
      ))}
    </group>
  );
}

export default function CratesScene({ pointer, reduced, active }) {
  return (
    <Canvas
      flat
      dpr={[1, 2]}
      gl={{ alpha: true, antialias: true, powerPreference: "high-performance" }}
      camera={{ fov: 32, position: [0, 0.1, 6.1], near: 0.1, far: 30 }}
      frameloop={reduced ? "demand" : active ? "always" : "never"}
      onCreated={({ gl, camera }) => {
        gl.setClearColor(0x000000, 0);
        camera.lookAt(0, 0, 0);
      }}
    >
      <StudioEnvironment />
      <ambientLight intensity={0.72} />
      <directionalLight position={[3.4, 4.6, 5]} intensity={1.5} color="#fff4e4" />
      <directionalLight position={[-4, -1.5, 3]} intensity={0.35} color="#ffd9c2" />
      <Crates pointer={pointer} reduced={reduced} />
    </Canvas>
  );
}
