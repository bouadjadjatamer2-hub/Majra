import { useLayoutEffect, useMemo, useRef } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import * as THREE from "three";
import { makeLeafGeometry } from "./leaf.js";

/* The manifesto dial in relief: six pointed leaf blades, five in ink and the
 * active one in vermilion, turning 60° per clause so the active leaf always
 * lands under the top registration notch. The camera is orthographic and
 * maps world [-1, 1] onto the same 224-unit box as the print dial in
 * Manifesto.jsx (ticks, rule, 01–06, ◎ hub), so the blades stay registered
 * to those marks at every size. The pointer only tilts the relief a few
 * degrees to catch the light; it never pulls the blades off-centre. */

const POP = "#f03a0f";
const INK = "#16140e";
const BLADES = 6;
const SIXTH = (Math.PI * 2) / 6;
const clamp01 = (v) => Math.min(1, Math.max(0, v));

const SPIN = { k: 74, d: 10.5 };
const BLADE = { k: 160, d: 15 };
const PULSE = { k: 150, d: 13 };
const INK_C = new THREE.Color(INK);
const POP_C = new THREE.Color(POP);

function MarkRig({ state, pointer }) {
  const root = useRef(null);
  const spinner = useRef(null);
  const blades = useRef([]);
  const mats = useRef([]);
  const tilt = useRef({ x: 0, y: 0 });
  const spin = useRef({ value: 0, velocity: 0 });
  const pop = useRef(Array.from({ length: BLADES }, () => ({ value: 0, velocity: 0 })));
  const pulse = useRef({ value: 0, velocity: 0 });
  const lastStep = useRef(state.current.step);

  const geometry = useMemo(() => makeLeafGeometry(), []);
  useLayoutEffect(() => () => geometry.dispose(), [geometry]);

  useFrame((clock, delta) => {
    if (!root.current || !spinner.current) return;
    const dt = Math.min(delta, 0.033);
    const t = clock.clock.elapsedTime;
    const { step, arr } = state.current;

    const ptr = pointer.current;
    const tx = ptr.on ? ptr.y * 0.085 : 0;
    const ty = ptr.on ? ptr.x * 0.085 : 0;
    const follow = 1 - Math.exp(-4.5 * dt);
    tilt.current.x += (tx - tilt.current.x) * follow;
    tilt.current.y += (ty - tilt.current.y) * follow;

    if (step !== lastStep.current) {
      lastStep.current = step;
      pulse.current.velocity += 5.5;
    }
    const pl = pulse.current;
    pl.value += pl.velocity * dt;
    pl.velocity += (-pl.value * PULSE.k - pl.velocity * PULSE.d) * dt;

    const enter = clamp01(arr);
    root.current.rotation.set(
      tilt.current.x + Math.sin(t * 0.33 + 0.5) * 0.012,
      tilt.current.y + Math.sin(t * 0.41) * 0.012,
      0
    );
    root.current.scale.setScalar((0.94 + 0.06 * enter) * (1 + 0.03 * pl.value));

    const s = spin.current;
    s.velocity += (step * SIXTH - s.value) * SPIN.k * dt;
    s.velocity *= Math.exp(-SPIN.d * dt);
    s.value += s.velocity * dt;
    spinner.current.rotation.z = s.value;

    for (let i = 0; i < BLADES; i += 1) {
      const b = pop.current[i];
      const goal = i === step ? 1 : 0;
      b.velocity += (goal - b.value) * BLADE.k * dt;
      b.velocity *= Math.exp(-BLADE.d * dt);
      b.value += b.velocity * dt;
      const a = clamp01(b.value);
      const mesh = blades.current[i];
      if (mesh) mesh.scale.set(1 + 0.045 * a, 1 + 0.02 * a, 1);
      const mat = mats.current[i];
      if (mat) mat.color.copy(INK_C).lerp(POP_C, a);
    }
  });

  return (
    <group ref={root}>
      <group ref={spinner}>
        {Array.from({ length: BLADES }, (_, i) => (
          <group key={i} rotation-z={-i * SIXTH}>
            <mesh
              ref={(node) => {
                blades.current[i] = node;
              }}
              geometry={geometry}
            >
              <meshLambertMaterial
                ref={(node) => {
                  mats.current[i] = node;
                }}
                color={INK}
              />
            </mesh>
          </group>
        ))}
      </group>
    </group>
  );
}

export default function MarkScene({ state, pointer, active }) {
  const camera = useMemo(() => {
    const cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 10);
    cam.position.set(0, 0, 5);
    cam.lookAt(0, 0, 0);
    cam.manual = true; // keep the square [-1, 1] frustum instead of pixel units
    cam.updateProjectionMatrix();
    return cam;
  }, []);

  return (
    <Canvas
      flat
      dpr={[1, 2]}
      gl={{ alpha: true, antialias: true, powerPreference: "high-performance" }}
      camera={camera}
      frameloop={active ? "always" : "never"}
      onCreated={({ gl }) => gl.setClearColor(0x000000, 0)}
    >
      {/* Lights are pre-divided by π (three.js Lambert BRDF), so a top face
          lit head-on renders at its own token colour: ink #16140e, vermilion
          #f03a0f. The off-axis key and warm fill give the bevels their edge. */}
      <ambientLight intensity={1.7} />
      <directionalLight position={[0.6, 0.9, 2.4]} intensity={1.32} color="#fff6ea" />
      <directionalLight position={[-1.6, 0.6, 1.4]} intensity={0.42} color="#ffe2cc" />
      <MarkRig state={state} pointer={pointer} />
    </Canvas>
  );
}
