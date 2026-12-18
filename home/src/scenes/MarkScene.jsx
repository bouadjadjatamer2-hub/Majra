import { useLayoutEffect, useMemo, useRef } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import * as THREE from "three";

/* The studio mark as a live object: six vermilion blades, an ink orbit ring
 * and a cream hub. It is the logo turned into a press dial — `state.current`
 * carries the active clause (0..5), and the star springs 60° for every step
 * while that clause's blade prints outward from the hub, so the finished
 * blade lands under the top registration notch and six clauses make exactly
 * one revolution. Tilt follows the pointer with a gentle idle sway. */

const POP = "#f03a0f";
const INK = "#16140e";
const CREAM = "#f3ecdf";
const GHOST = "#c9bca5";

const BLADES = 6;
const TAU = Math.PI * 2;
const SIXTH = TAU / 6;
const BLADE_ANGLE0 = Math.PI / 2; // registration notch sits at 12 o'clock (+Y)
const clamp01 = (v) => Math.min(1, Math.max(0, v));

/* Under-damped springs: the star swings past the notch and settles back,
 * each blade plucks past full length as it prints, and the whole dial takes
 * a short punch on every step. */
const SPIN = { k: 78, d: 10.5 };
const BLADE = { k: 210, d: 13 };
const PULSE = { k: 150, d: 12 };

function makeBlade(width, depth, bevel) {
  const hw = width / 2;
  const shape = new THREE.Shape();
  shape.moveTo(0.11, -hw);
  shape.lineTo(1.34, -hw);
  shape.lineTo(1.34, hw);
  shape.lineTo(0.11, hw);
  shape.closePath();
  const geo = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: true,
    bevelThickness: bevel,
    bevelSize: bevel,
    bevelSegments: 2,
    steps: 1,
    curveSegments: 1,
  });
  geo.translate(0, 0, -depth / 2);
  return geo;
}

function StudioEnvironment({ intensity }) {
  const gl = useThree((state) => state.gl);
  const scene = useThree((state) => state.scene);
  const invalidate = useThree((state) => state.invalidate);
  useLayoutEffect(() => {
    const pmrem = new THREE.PMREMGenerator(gl);
    const env = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
    scene.environment = env;
    scene.environmentIntensity = intensity;
    pmrem.dispose();
    invalidate();
    return () => {
      scene.environment = null;
      env.dispose();
    };
  }, [gl, scene, intensity, invalidate]);
  return null;
}

function MarkRig({ state, pointer }) {
  const root = useRef(null);
  const spinner = useRef(null);
  const ring = useRef(null);
  const lit = useRef([]);
  const tilt = useRef({ x: 0, y: 0 });
  const spin = useRef({ value: -SIXTH, velocity: 0 });
  const blades = useRef(Array.from({ length: BLADES }, () => ({ value: 0, velocity: 0 })));
  const pulse = useRef({ value: 0, velocity: 0 });
  const lastStep = useRef(state.current.step);

  const geometry = useMemo(
    () => ({
      ghost: makeBlade(0.06, 0.026, 0.005),
      blade: makeBlade(0.115, 0.05, 0.009),
      ring: new THREE.TorusGeometry(0.84, 0.022, 20, 128, Math.PI * 1.56),
    }),
    []
  );
  useLayoutEffect(
    () => () => {
      geometry.ghost.dispose();
      geometry.blade.dispose();
      geometry.ring.dispose();
    },
    [geometry]
  );

  /* Blade 0 starts at 2 o'clock (150°) and blade i sits 60° further on, so
   * after turning -(step + 1) × 60° the active blade is at 12 o'clock. */
  const angles = useMemo(
    () => Array.from({ length: BLADES }, (_, i) => BLADE_ANGLE0 + ((i + 1) * Math.PI) / 3),
    []
  );

  useFrame((clock, delta) => {
    if (!root.current || !spinner.current) return;
    const dt = Math.min(delta, 0.033);
    const t = clock.clock.elapsedTime;
    const { step, arr } = state.current;

    const ptr = pointer.current;
    const tx = ptr.on ? ptr.y * 0.15 : 0;
    const ty = ptr.on ? ptr.x * 0.22 : 0;
    const follow = 1 - Math.exp(-4.5 * dt);
    tilt.current.x += (tx - tilt.current.x) * follow;
    tilt.current.y += (ty - tilt.current.y) * follow;

    if (step !== lastStep.current) {
      lastStep.current = step;
      pulse.current.velocity += 6.5;
    }
    const pl = pulse.current;
    pl.value += pl.velocity * dt;
    pl.velocity += (-pl.value * PULSE.k - pl.velocity * PULSE.d) * dt;

    const enter = 1 - clamp01(arr);
    root.current.rotation.set(
      0.255 + tilt.current.x + Math.sin(t * 0.31 + 0.6) * 0.03 + pl.value * 0.03,
      -0.34 + tilt.current.y + Math.sin(t * 0.43) * 0.04 - pl.value * 0.03,
      0
    );
    root.current.scale.setScalar((1.0 + 0.1 * clamp01(arr)) * (1 + 0.055 * pl.value));

    const target = -((step + 1) * SIXTH);
    const s = spin.current;
    s.velocity += (target - s.value) * SPIN.k * dt;
    s.velocity *= Math.exp(-SPIN.d * dt);
    s.value += s.velocity * dt;
    spinner.current.rotation.z = s.value + enter * 0.62 + Math.sin(t * 0.36) * 0.012;
    if (ring.current) ring.current.rotation.x = 0.12 + Math.sin(t * 0.29) * 0.05;

    for (let i = 0; i < BLADES; i += 1) {
      const node = lit.current[i];
      if (!node) continue;
      const b = blades.current[i];
      const goal = i <= step ? 1 : 0;
      b.velocity += (goal - b.value) * BLADE.k * dt;
      b.velocity *= Math.exp(-BLADE.d * dt);
      b.value += b.velocity * dt;
      node.visible = b.value > 0.004;
      node.scale.x = Math.max(0.004, b.value);
    }
  });

  return (
    <group ref={root} rotation={[0.255, -0.34, 0]} scale={1.0}>
      <group ref={spinner}>
        {angles.map((angle, i) => (
          <group key={i} rotation-z={angle}>
            <mesh geometry={geometry.ghost} position={[0, 0, -0.02]}>
              <meshStandardMaterial color={GHOST} roughness={0.86} metalness={0} />
            </mesh>
            <mesh
              ref={(node) => {
                lit.current[i] = node;
              }}
              geometry={geometry.blade}
              position={[0, 0, 0.018]}
              visible={false}
            >
              <meshStandardMaterial color={POP} roughness={0.5} metalness={0.02} />
            </mesh>
          </group>
        ))}
        <mesh ref={ring} geometry={geometry.ring} position={[0, 0, 0.085]} rotation={[0.12, 0, 0.75]}>
          <meshStandardMaterial color={INK} roughness={0.46} metalness={0.04} />
        </mesh>
        <mesh position={[0, 0, 0.1]}>
          <sphereGeometry args={[0.105, 32, 32]} />
          <meshStandardMaterial color={CREAM} roughness={0.6} metalness={0} />
        </mesh>
      </group>
    </group>
  );
}

export default function MarkScene({ state, pointer, active }) {
  return (
    <Canvas
      flat
      dpr={[1, 2]}
      gl={{ alpha: true, antialias: true, powerPreference: "high-performance" }}
      camera={{ fov: 30, position: [0, 0, 6.5], near: 0.1, far: 30 }}
      frameloop={active ? "always" : "never"}
      onCreated={({ gl, camera }) => {
        gl.setClearColor(0x000000, 0);
        camera.lookAt(0, 0, 0);
      }}
    >
      <StudioEnvironment intensity={0.38} />
      <ambientLight intensity={0.52} />
      <directionalLight position={[4.2, 5.6, 4.4]} intensity={1.85} color="#fff4e4" />
      <directionalLight position={[-4, 1.4, 3.6]} intensity={0.55} color="#ffdcc4" />
      <MarkRig state={state} pointer={pointer} />
    </Canvas>
  );
}
