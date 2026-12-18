import { Suspense, useRef } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import ErrorBoundary from "../ErrorBoundary.jsx";
import { useInView, useSectionProgress } from "../hooks.js";

/* 06 · Install ring — a vermilion arc, a cream slug and a cream tip that
 * turn with scroll behind the install block. It is the last piece of the
 * hero's print kit down the page. The Canvas sits inside an error boundary
 * so a blocked or failed WebGL context can never take the page down; the
 * copy simply stays on paper. */

const POP = "#f03a0f";
const CREAM = "#f7f1e4";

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

export function CtaScene({ progress, reduced, active }) {
  return (
    <ErrorBoundary fallback={null}>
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
    </ErrorBoundary>
  );
}

/* DOM wrapper that measures its own scroll window. Kept separate from the
 * canvas so the Canvas never wraps a ref around itself. */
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
