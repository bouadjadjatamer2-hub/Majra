import { useLayoutEffect, useMemo, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";
import { clamp01 } from "../hooks.js";

/* Hero stage 01b — Paper scraps & ink drops.
 *
 * Eight small meshes (cream / vermilion paper shards, glossy vermilion ink
 * drops) flank the title on ink. They bob on their own phase, lean with the
 * pointer, and lift toward the lens as the hero scrolls out (sin(π·progress),
 * pure function of scroll so scrolling back retraces the same frames). They
 * stay clear of the 60px header via the same screen ceiling as the flock. */

const LOOK_Y = 0.08;
const CAM_Z = 6.2;
const ES = Math.tan((30 * Math.PI) / 360);
const TOP_TAN = (0.5 - 0.075) * 2 * ES;

const damp = (current, target, lambda, dt) => current + (target - current) * (1 - Math.exp(-lambda * dt));

function mulberry32(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export default function Scraps({ progress, pointer, reduced }) {
  const group = useRef(null);
  const meshes = useRef([]);
  const clock = useRef({ px: 0, py: 0 });
  const { size, invalidate } = useThree();
  const viewH = 2 * Math.tan((30 * Math.PI) / 360) * CAM_Z;
  const viewW = viewH * (size.width / Math.max(1, size.height));

  const items = useMemo(() => {
    const rnd = mulberry32(0x5c4a);
    const count = viewW < 2.4 ? 5 : 8;
    const colors = ["#efe7d9", "#efe7d9", "#f03a0f", "#9a9080"];
    return Array.from({ length: count }, (_, i) => {
      const drop = i % 3 === 1;
      const side = i % 2 === 0 ? -1 : 1;
      const z = 0.15 + rnd() * 0.6;
      const k = (CAM_Z - z) / CAM_Z;
      const xMax = viewW * 0.5 * k * 0.92;
      const sx = Math.min(0.92, 0.56 + rnd() * 0.36);
      return {
        drop,
        color: drop ? "#f03a0f" : colors[i % colors.length],
        x: side * sx * xMax,
        y: LOOK_Y * 0.4 + rnd() * 0.95,
        z,
        size: drop ? 0.04 + rnd() * 0.03 : 0.09 + rnd() * 0.08,
        rx: rnd() * Math.PI,
        ry: rnd() * Math.PI,
        rz: rnd() * Math.PI,
        spinX: (rnd() - 0.5) * 0.7,
        spinY: (rnd() - 0.5) * 0.8,
        spinZ: (rnd() - 0.5) * 0.6,
        phase: rnd() * Math.PI * 2,
        speed: 0.5 + rnd() * 0.7,
        par: 0.4 + rnd() * 0.6,
      };
    });
  }, [viewW]);

  const materials = useMemo(() => {
    const map = new Map();
    const get = (color, rough) => {
      const key = `${color}-${rough}`;
      if (!map.has(key)) {
        map.set(key, new THREE.MeshStandardMaterial({ color, roughness: rough, metalness: 0.04, side: THREE.DoubleSide }));
      }
      return map.get(key);
    };
    return { get, dispose: () => map.forEach((m) => m.dispose()) };
  }, []);

  useLayoutEffect(() => () => materials.dispose(), [materials]);

  const pose = (mesh, it, t, px, py, p) => {
    const z = it.z + p * 1.2;
    const ceiling = LOOK_Y + TOP_TAN * (CAM_Z - z);
    const lift = Math.sin(Math.PI * p) * (0.55 + it.z * 0.45);
    const x = it.x + Math.sin(t * it.speed + it.phase) * 0.035 + px * it.par * 0.16;
    const y = Math.min(
      ceiling - 0.05,
      it.y + Math.sin(t * it.speed * 0.8 + it.phase * 1.3) * 0.03 + lift * 0.85 + py * it.par * 0.1
    );
    mesh.position.set(x, y, z);
    mesh.rotation.set(it.rx + t * it.spinX + p * it.spinX * 5, it.ry + t * it.spinY, it.rz + t * it.spinZ + px * it.par * 0.4);
  };

  // Reduced motion: one static composition, painted whenever the layout changes.
  useLayoutEffect(() => {
    if (!reduced) return;
    items.forEach((it, i) => {
      const mesh = meshes.current[i];
      if (mesh) pose(mesh, it, 0, 0, 0, 0);
    });
    invalidate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [items, reduced, invalidate]);

  useFrame((state, delta) => {
    if (reduced) return;
    const dt = Math.min(delta, 0.05);
    if (dt <= 0) return;
    const c = clock.current;
    const tx = pointer.current.on ? pointer.current.x : 0;
    const ty = pointer.current.on ? pointer.current.y : 0;
    c.px = damp(c.px, tx, 5, dt);
    c.py = damp(c.py, ty, 5, dt);
    const t = state.clock.elapsedTime;
    const p = clamp01(progress.current);
    items.forEach((it, i) => {
      const mesh = meshes.current[i];
      if (mesh) pose(mesh, it, t, c.px, c.py, p);
    });
    if (group.current) group.current.rotation.z = Math.sin(t * 0.2) * 0.01;
  });

  return (
    <group ref={group}>
      {items.map((it, i) => (
        <mesh
          key={i}
          ref={(node) => {
            meshes.current[i] = node;
          }}
          material={materials.get(it.color, it.drop ? 0.3 : 0.7)}
          scale={it.drop ? [it.size, it.size * 1.35, it.size] : [it.size * 1.7, it.size, it.size * 0.14]}
        >
          {it.drop ? <sphereGeometry args={[1, 18, 14]} /> : i % 4 === 3 ? <circleGeometry args={[1, 3]} /> : <boxGeometry args={[1, 1, 0.1]} />}
        </mesh>
      ))}
    </group>
  );
}
