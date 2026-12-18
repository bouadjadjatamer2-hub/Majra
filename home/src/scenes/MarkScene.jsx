import { useLayoutEffect, useMemo, useRef } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import * as THREE from "three";

/* The studio mark as a live object: six vermilion blades, an ink orbit ring
 * and a cream hub. It is the logo turned into a press dial — each manifesto
 * clause prints one blade outward from the hub while the star turns 60°, so
 * the finished blade lands under the top registration notch and six clauses
 * make exactly one revolution. Every pose is a pure function of
 * `state.current` ({ q, arr } written by Manifesto.jsx) plus a slow idle
 * sway and pointer tilt. */

const POP = "#f03a0f";
const INK = "#16140e";
const CREAM = "#f3ecdf";
const GHOST = "#c9bca5";

const BLADES = 6;
const TAU = Math.PI * 2;
const SIXTH = TAU / 6;
const BLADE_ANGLE0 = Math.PI / 2; // registration notch sits at 12 o'clock (+Y)
const smooth = (t) => t * t * (3 - 2 * t);
const clamp01 = (v) => Math.min(1, Math.max(0, v));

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

function MarkRig({ state, pointer, ranges }) {
  const root = useRef(null);
  const spinner = useRef(null);
  const ring = useRef(null);
  const lit = useRef([]);
  const tilt = useRef({ x: 0, y: 0 });

  const geometry = useMemo(
    () => ({
      ghost: makeBlade(0.08, 0.04, 0.008),
      blade: makeBlade(0.17, 0.085, 0.016),
      ring: new THREE.TorusGeometry(0.8, 0.04, 20, 128, Math.PI * 1.56),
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

  /* Blade 0 starts at 2 o'clock (150°) and blade i sits 60° further on. */
  const angles = useMemo(
    () => Array.from({ length: BLADES }, (_, i) => BLADE_ANGLE0 + ((i + 1) * Math.PI) / 3),
    []
  );

  useFrame((clock, delta) => {
    if (!root.current || !spinner.current) return;
    const dt = Math.min(delta, 0.05);
    const t = clock.clock.elapsedTime;
    const { q, arr } = state.current;

    const ptr = pointer.current;
    const tx = ptr.on ? ptr.y * 0.15 : 0;
    const ty = ptr.on ? ptr.x * 0.22 : 0;
    const follow = 1 - Math.exp(-4.5 * dt);
    tilt.current.x += (tx - tilt.current.x) * follow;
    tilt.current.y += (ty - tilt.current.y) * follow;

    const enter = 1 - clamp01(arr);
    root.current.rotation.set(
      0.255 + tilt.current.x + Math.sin(t * 0.31 + 0.6) * 0.03,
      -0.34 + tilt.current.y + Math.sin(t * 0.43) * 0.04,
      0
    );
    root.current.scale.setScalar(1.0 + 0.1 * clamp01(arr));

    /* Find the clause being read and how far through it we are; the star
     * turns one sixth per clause so the printing blade lands on the notch. */
    let idx = 0;
    for (let i = 0; i < BLADES; i += 1) {
      const r = ranges[i];
      if (r && q >= r[0]) idx = i;
    }
    const [a, b] = ranges[idx] || [0, 1 / BLADES];
    const local = smooth(clamp01((q - a) / Math.max(1e-4, b - a)));
    spinner.current.rotation.z = -(idx + local) * SIXTH + enter * 0.62 + Math.sin(t * 0.36) * 0.012;
    if (ring.current) ring.current.rotation.x = 0.12 + Math.sin(t * 0.29) * 0.05;

    for (let i = 0; i < BLADES; i += 1) {
      const node = lit.current[i];
      if (!node) continue;
      const [ra, rb] = ranges[i] || [i / BLADES, (i + 1) / BLADES];
      const p = smooth(clamp01((q - ra) / Math.max(1e-4, rb - ra)));
      node.visible = p > 0.004;
      node.scale.x = Math.max(0.004, p);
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
              <meshStandardMaterial color={POP} roughness={0.44} metalness={0.02} />
            </mesh>
          </group>
        ))}
        <mesh ref={ring} geometry={geometry.ring} position={[0, 0, 0.085]} rotation={[0.12, 0, 0.75]}>
          <meshStandardMaterial color={INK} roughness={0.46} metalness={0.04} />
        </mesh>
        <mesh position={[0, 0, 0.1]}>
          <sphereGeometry args={[0.145, 32, 32]} />
          <meshStandardMaterial color={CREAM} roughness={0.6} metalness={0} />
        </mesh>
      </group>
    </group>
  );
}

export default function MarkScene({ state, pointer, ranges, active }) {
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
      <MarkRig state={state} pointer={pointer} ranges={ranges} />
    </Canvas>
  );
}
