import { Suspense, useRef } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import * as THREE from "three";
import { useInView, useSectionProgress } from "../hooks.js";

/* Two small R3F stages that keep the hero's print kit alive down the page:
 * a vermilion asterisk beside the manifesto and the vermilion ring + cream
 * slug behind the install block. Both are primitives, no extra assets. */

const INK = "#16140e";
const POP = "#f03a0f";
const CREAM = "#f7f1e4";

function Asterisk({ progress, reduced }) {
  const group = useRef(null);
  const pose = useRef({ a: 0, b: 0 });

  useFrame((state, delta) => {
    const node = group.current;
    if (!node) return;
    if (reduced) {
      node.rotation.set(0.28, -0.32, 0.18);
      return;
    }
    const dt = Math.min(delta, 0.05);
    const elapsed = state.clock.elapsedTime;
    const p = Math.min(1, Math.max(0, progress.current));
    const ease = 1 - Math.exp(-4 * dt);
    pose.current.b += (p - pose.current.b) * ease;
    pose.current.a += (elapsed - pose.current.a) * ease;
    const q = pose.current.b;
    const t = pose.current.a;
    node.rotation.set(0.24 - q * 0.35, -0.38 + q * 1.75 + Math.sin(t * 0.3) * 0.08, 0.16 + q * 0.55);
  });

  return (
    <group ref={group} rotation={[0.28, -0.32, 0.18]} scale={0.94}>
      {[0, Math.PI / 3, (Math.PI * 2) / 3].map((angle) => (
        <mesh key={angle} rotation-z={angle} castShadow={false}>
          <boxGeometry args={[1.62, 0.21, 0.21]} />
          <meshStandardMaterial color={POP} roughness={0.34} metalness={0} />
        </mesh>
      ))}
      <mesh rotation={[Math.PI / 2.55, 0.2, 0]}>
        <torusGeometry args={[0.93, 0.045, 18, 96, Math.PI * 1.56]} />
        <meshStandardMaterial color={INK} roughness={0.44} metalness={0} />
      </mesh>
      <mesh>
        <sphereGeometry args={[0.14, 24, 24]} />
        <meshStandardMaterial color={CREAM} roughness={0.6} metalness={0} />
      </mesh>
    </group>
  );
}

function RingAct({ progress, reduced }) {
  const group = useRef(null);
  const ring = useRef(null);
  const slug = useRef(null);

  useFrame((state, delta) => {
    const node = group.current;
    if (!node) return;
    if (reduced) {
      node.rotation.set(0.32, -0.52, -0.34);
      return;
    }
    const dt = Math.min(delta, 0.05);
    const elapsed = state.clock.elapsedTime;
    const p = Math.min(1, Math.max(0, progress.current));
    const ease = 1 - Math.exp(-4 * dt);
    const pose = node.userData;
    pose.p = (pose.p || 0) + (p - (pose.p || 0)) * ease;
    pose.t = (pose.t || 0) + (elapsed - (pose.t || 0)) * ease;
    const q = pose.p;
    const t = pose.t;
    node.rotation.set(0.3 + Math.sin(t * 0.35) * 0.05, -0.52 + q * 1.5, -0.34 + q * 0.6);
    if (ring.current) {
      ring.current.rotation.z = 0.4 + q * 0.9 + Math.sin(t * 0.3) * 0.08;
    }
    if (slug.current) {
      slug.current.position.x = 0.25 - q * 0.7;
      slug.current.position.y = -0.55 + q * 0.3;
      slug.current.rotation.z = -0.52 - q * 0.25 + Math.sin(t * 0.45) * 0.04;
    }
  });

  return (
    <group ref={group} rotation={[0.32, -0.52, -0.34]}>
      <mesh ref={ring} rotation={[0.2, 0.1, 0.4]}>
        <torusGeometry args={[1.72, 0.115, 24, 128, Math.PI * 1.52]} />
        <meshStandardMaterial color={POP} roughness={0.3} metalness={0} />
      </mesh>
      <mesh ref={slug} position={[0.25, -0.55, 0.2]} rotation={[0, 0.15, -0.52]}>
        <boxGeometry args={[2.5, 0.19, 0.19]} />
        <meshStandardMaterial color={CREAM} roughness={0.42} metalness={0} />
      </mesh>
      <mesh position={[0.2, 0.15, 0.25]}>
        <sphereGeometry args={[0.13, 24, 24]} />
        <meshStandardMaterial color={CREAM} roughness={0.45} metalness={0} />
      </mesh>
    </group>
  );
}

function Lights() {
  return (
    <>
      <hemisphereLight args={["#fff7ea", "#b9a88f", 1.8]} />
      <ambientLight intensity={0.34} />
      <directionalLight position={[3, 4, 5]} intensity={2.1} color="#fff2df" />
      <directionalLight position={[-4, -1, 3]} intensity={0.55} color="#ffd6bd" />
    </>
  );
}

export function AsteriskScene({ progress, reduced, active }) {
  return (
    <Canvas
      flat
      dpr={[1, 2]}
      gl={{ antialias: true, alpha: true }}
      camera={{ fov: 30, near: 0.1, far: 30, position: [0, 0.25, 5.3] }}
      frameloop={reduced ? "demand" : active ? "always" : "never"}
    >
      <Suspense fallback={null}>
        <Lights />
        <Asterisk progress={progress} reduced={reduced} />
      </Suspense>
    </Canvas>
  );
}

export function CtaScene({ progress, reduced, active }) {
  return (
    <Canvas
      flat
      dpr={[1, 2]}
      gl={{ antialias: true, alpha: true }}
      camera={{ fov: 33, near: 0.1, far: 30, position: [0.15, 0.1, 5.9] }}
      frameloop={reduced ? "demand" : active ? "always" : "never"}
    >
      <Suspense fallback={null}>
        <Lights />
        <RingAct progress={progress} reduced={reduced} />
      </Suspense>
    </Canvas>
  );
}

/* DOM wrappers that measure their own scroll window. Kept separate from the
 * canvases so the Canvas never wraps a ref around itself. */
export function ManifestoStage({ reduced }) {
  const ref = useRef(null);
  const progress = useSectionProgress(ref);
  const active = useInView(ref);
  return (
    <div className="stage-fill" ref={ref}>
      <AsteriskScene progress={progress} reduced={reduced} active={active} />
    </div>
  );
}

export function CtaStage({ reduced }) {
  const ref = useRef(null);
  const progress = useSectionProgress(ref);
  const active = useInView(ref, "160px 0px");
  return (
    <div className="cta-scene" ref={ref} aria-hidden="true">
      <CtaScene progress={progress} reduced={reduced} active={active} />
    </div>
  );
}
