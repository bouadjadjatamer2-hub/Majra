import { useLayoutEffect, useMemo, useRef } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import * as THREE from "three";
import ErrorBoundary from "../ErrorBoundary.jsx";
import { useInView, useSectionProgress } from "../hooks.js";
import { makeLeafGeometry } from "./leaf.js";

/* 06 · Install seal — the six-leaf mark from the manifesto dial enlarged as a
 * printed seal on the ink sheet: five paper blades, one vermilion, with the
 * ◎ hub cut in paper. It turns with the section and tilts a few degrees for
 * light. The Canvas sits inside an error boundary so a blocked WebGL context
 * leaves the ink sheet and its type intact. */

const POP = "#f03a0f";
const CREAM = "#f3ecdf";
const INK = "#16140e";
const SIXTH = (Math.PI * 2) / 6;
const clamp01 = (v) => Math.min(1, Math.max(0, v));

function SealAct({ progress, reduced }) {
  const group = useRef(null);
  const spinner = useRef(null);
  const geometry = useMemo(() => makeLeafGeometry({ depth: 0.026, bevel: 0.008 }), []);
  useLayoutEffect(() => () => geometry.dispose(), [geometry]);

  useFrame((state, delta) => {
    const node = group.current;
    if (!node) return;
    if (reduced) {
      node.rotation.set(0.16, -0.22, -0.12);
      if (spinner.current) spinner.current.rotation.z = 0.2;
      return;
    }
    const dt = Math.min(delta, 0.05);
    const elapsed = state.clock.elapsedTime;
    const p = clamp01(progress.current);
    const ease = 1 - Math.exp(-4 * dt);
    const pose = node.userData;
    pose.p = (pose.p || 0) + (p - (pose.p || 0)) * ease;
    pose.t = (pose.t || 0) + (elapsed - (pose.t || 0)) * ease;
    const q = pose.p;
    const t = pose.t;
    node.rotation.set(0.16 + Math.sin(t * 0.3) * 0.03, -0.22 + Math.sin(t * 0.24 + 0.8) * 0.04, -0.12);
    node.scale.setScalar(0.92 + q * 0.04);
    if (spinner.current) {
      spinner.current.rotation.z = q * SIXTH * 1.4 + Math.sin(t * 0.22) * 0.06;
    }
  });

  return (
    <group ref={group} rotation={[0.16, -0.22, -0.12]} scale={0.92}>
      <group ref={spinner}>
        {Array.from({ length: 6 }, (_, i) => (
          <group key={i} rotation-z={-i * SIXTH}>
            <mesh geometry={geometry}>
              <meshLambertMaterial color={i === 0 ? POP : CREAM} />
            </mesh>
          </group>
        ))}
      </group>
      {/* ◎ hub: ink disc covers the blade roots, paper ring + paper dot on top */}
      <mesh position={[0, 0, 0.028]}>
        <circleGeometry args={[0.068, 48]} />
        <meshBasicMaterial color={INK} />
      </mesh>
      <mesh position={[0, 0, 0.034]}>
        <torusGeometry args={[0.062, 0.0078, 14, 56]} />
        <meshLambertMaterial color={CREAM} />
      </mesh>
      <mesh position={[0, 0, 0.04]}>
        <circleGeometry args={[0.023, 32]} />
        <meshBasicMaterial color={CREAM} />
      </mesh>
    </group>
  );
}

/* Same π-calibrated lights as the dial, so cream blades read #f3ecdf and the
 * vermilion blade #f03a0f on the ink sheet. */
function Lights() {
  return (
    <>
      <ambientLight intensity={1.7} />
      <directionalLight position={[0.6, 0.9, 2.4]} intensity={1.32} color="#fff6ea" />
      <directionalLight position={[-1.6, 0.6, 1.4]} intensity={0.42} color="#ffe2cc" />
    </>
  );
}

export function CtaScene({ progress, reduced, active }) {
  const camera = useMemo(() => {
    const cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 20);
    cam.position.set(0, 0, 6);
    cam.lookAt(0, 0, 0);
    cam.manual = true;
    cam.updateProjectionMatrix();
    return cam;
  }, []);

  return (
    <ErrorBoundary fallback={null}>
      <Canvas
        flat
        dpr={[1, 2]}
        gl={{ antialias: true, alpha: true }}
        camera={camera}
        frameloop={reduced ? "demand" : active ? "always" : "never"}
      >
        <Lights />
        <SealAct progress={progress} reduced={reduced} />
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
