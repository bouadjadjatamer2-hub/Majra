import { Suspense, useLayoutEffect, useMemo, useRef } from "react";
import { Canvas, useFrame, useLoader, useThree } from "@react-three/fiber";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import * as THREE from "three";
import { clamp01 } from "../hooks.js";
import Scraps from "./Scraps.jsx";

/* Hero stage 01 — Paper Swarm.
 *
 * Two Blender-authored swifts (studio/3d/swarm → assets/models/paper-swift.glb,
 * 178 kB) are instanced into a flock of up to 80 birds across the three print
 * colours: 18 InstancedMesh draws (2 species × 3 colours × body + two wings),
 * no shadows, no floor, transparent canvas.
 *
 *   scroll   `progress` is the raw 0→1 hero exit progress from ScrollTrigger in
 *            Hero.jsx (the hero scrolls away in normal flow, no pin), written
 *            every scroll frame. Positions are a pure function of progress:
 *            sin(π·progress) lifts every bird out of its slot in the top band
 *            along its own swoop toward the lens, then back home before the
 *            hero has fully left. Nothing lags, so scrolling up retraces the
 *            same frames.
 *   pointer  birds inside the cursor's radius orbit it, flap harder, and are
 *            carried by the cursor's wake (springy offset on top, not on scroll).
 *   click    a primary click bursts birds radially out of that spot, then the
 *            offset springs back. */
const MODEL_URL = "assets/models/paper-swift.glb";
const MAX_SLOT = 24; // instanced capacity per species × colour
const LOOK_Y = 0.08;
const CAM_Z = 6.2;
const BASE_YAW = -0.62; // three-quarter facing so the wing pans read
const ES = Math.tan((30 * Math.PI) / 360);
const SY_LO = 0.075; // top row of the flock clears the 56px header bar
const SY_HI = 0.34;
const TOP_TAN = (0.5 - SY_LO) * 2 * ES; // upward tan limit that keeps the header clear
const POINTER_Z = 0.35;
const SPRING = 7.5; // reactive offsets (pointer / click) spring back to the scroll pose
const DRAG = 2.4;
const SCROLL_LEAN = 0.55; // how far a bird leans into its swoop velocity
const FOLLOW = 8; // heading slerp rate

/* Night-edition palette: the hero sits on ink, so the flock reads as paper
 * cream, vermilion, and warm smoke instead of dark ink. */
const COLORS = [
  { key: "cream", color: "#efe7d9", roughness: 0.66, metalness: 0.0 },
  { key: "pop", color: "#f03a0f", roughness: 0.46, metalness: 0.02 },
  { key: "smoke", color: "#9a9080", roughness: 0.72, metalness: 0.0 },
];

const SPECIES = [
  { key: "swift", prefix: "Swift_", size: [0.82, 1.14], flap: [4.2, 7.0] },
  { key: "swallow", prefix: "Swallow_", size: [0.72, 1.0], flap: [4.6, 7.4] },
];

const damp = (current, target, lambda, dt) => current + (target - current) * (1 - Math.exp(-lambda * dt));

function mulberry32(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const UP = new THREE.Vector3(0, 1, 0);
const X_AXIS = new THREE.Vector3(1, 0, 0);
const ZERO = new THREE.Vector3();
const _f = new THREE.Vector3();
const _y = new THREE.Vector3();
const _z = new THREE.Vector3();
const _basis = new THREE.Matrix4();
const _q = new THREE.Quaternion();
const _qr = new THREE.Quaternion();
const _body = new THREE.Matrix4();
const _wing = new THREE.Matrix4();
const _scale = new THREE.Vector3();
const _flap = new THREE.Matrix4();
const _pivotL = new THREE.Matrix4();
const _pivotR = new THREE.Matrix4();
const _ray = new THREE.Vector3();
const _pl = new THREE.Vector3();
const _v = new THREE.Vector3();

/* Forward leans toward velocity only a little: enough to read as reaction,
 * but never so far that the bird turns head-on to the lens and loses its
 * sleek side profile. The span axis stays horizontal so banking is a roll. */
function aimQuaternion(bird, vel, t, out) {
  const sp = Math.hypot(vel.x, vel.y, vel.z);
  if (sp > 1e-4) {
    const k = Math.min(0.42, sp * 0.32) / sp;
    _f.set(bird.dir.x + vel.x * k, bird.dir.y + vel.y * k * 0.7, bird.dir.z + vel.z * k * 0.45);
  } else {
    _f.copy(bird.dir);
  }
  if (_f.lengthSq() < 1e-6) _f.copy(bird.dir);
  else _f.normalize();
  _z.crossVectors(_f, UP);
  if (_z.lengthSq() < 1e-4) _z.set(0, 0, 1);
  else _z.normalize();
  _y.crossVectors(_z, _f);
  _basis.makeBasis(_f, _y, _z);
  out.setFromRotationMatrix(_basis);
  const bank = THREE.MathUtils.clamp(
    bird.bank + Math.sin(t * 0.7 * bird.drift + bird.phase) * 0.16 - vel.z * 0.12,
    -0.55,
    0.55
  );
  _qr.setFromAxisAngle(X_AXIS, bank);
  out.multiply(_qr);
  // Per-bird yaw turns the bird toward the lens for a three-quarter view
  // without rotating the flock layout (which would skew it in perspective).
  _qr.setFromAxisAngle(UP, bird.yaw);
  return out.premultiply(_qr);
}

function writeBird(bird, flap, scaleBoost, sets) {
  const set = sets[bird.kind * 3 + bird.tint];
  if (!set || !set[0]) return;
  _body.compose(bird.pos, bird.q, _scale.setScalar(bird.scale * scaleBoost));
  set[0].setMatrixAt(bird.order, _body);
  _wing.multiplyMatrices(_body, _pivotL).multiply(_flap.makeRotationX(flap));
  set[1].setMatrixAt(bird.order, _wing);
  _wing.multiplyMatrices(_body, _pivotR).multiply(_flap.makeRotationX(-flap));
  set[2].setMatrixAt(bird.order, _wing);
}

function flush(sets, counts) {
  for (let s = 0; s < sets.length; s += 1) {
    const set = sets[s];
    if (!set || !set[0]) continue;
    for (let part = 0; part < 3; part += 1) {
      set[part].count = counts[s];
      set[part].instanceMatrix.needsUpdate = true;
    }
  }
}

/* Rest slots: a jittered grid across the band above the headline, minus the
 * eyebrow (top-left) and side note (top-right). Peak slots: screen-fraction
 * targets spread over the whole viewport, close to the lens. */
function buildFlock(viewW, viewH) {
  const rnd = mulberry32(0x5eed);
  const base = Math.max(viewW * 0.024, viewH * 0.03);
  const active = viewW < 2.0 ? 26 : viewW < 3.0 ? 42 : viewW < 4.6 ? 58 : 80;
  const depth = viewW * 0.15;
  const rows = viewW < 4.6 ? 4 : 5;
  const cols = Math.ceil(active / rows) + 2;
  const slots = [];
  for (let r = 0; r < rows; r += 1) {
    for (let c = 0; c < cols; c += 1) {
      const sx = 0.028 + ((c + 0.5 + (rnd() - 0.5) * 0.8) / cols) * 0.944;
      const sy = SY_LO + ((r + 0.5 + (rnd() - 0.5) * 0.8) / rows) * (SY_HI - SY_LO);
      if (sy < 0.14 && sx < 0.2) continue;
      if (sy < 0.17 && sx > 0.84) continue;
      slots.push({ sx, sy });
    }
  }
  for (let i = slots.length - 1; i > 0; i -= 1) {
    const j = Math.floor(rnd() * (i + 1));
    const tmp = slots[i];
    slots[i] = slots[j];
    slots[j] = tmp;
  }
  const count = Math.min(active, slots.length);
  const counts = [0, 0, 0, 0, 0, 0];
  const birds = [];
  for (let i = 0; i < count; i += 1) {
    const kind = i % 2;
    const mod = i % 9;
    // 5/9 paper cream, 2/9 vermilion, 2/9 warm smoke — interleaved across slots.
    const tint = mod === 1 || mod === 5 ? 1 : mod === 3 || mod === 8 ? 2 : 0;
    const order = counts[kind * 3 + tint];
    counts[kind * 3 + tint] += 1;
    const { sx, sy } = slots[i];
    const u = (sx - 0.5) * 2;
    const v = (sy - SY_LO) / (SY_HI - SY_LO);
    // Depth: vermilion leans near, smoke leans far, paper fills between.
    let z = (rnd() * 2 - 1) * depth + (tint === 1 ? depth * 0.35 : tint === 2 ? -depth * 0.3 : 0);
    z = THREE.MathUtils.clamp(z, -depth * 1.2, depth * 1.2);
    // Screen fractions are projected back to each bird's own depth so the
    // composition holds however far a bird sits from the z=0 plane.
    const k = (CAM_Z - z) / CAM_Z;
    const rest = new THREE.Vector3(u * 0.5 * viewW * k, LOOK_Y + (0.5 - sy) * viewH * k, z);
    const u2 = u * (0.62 + rnd() * 0.12) + (rnd() - 0.5) * 0.1;
    const sy2 = 0.07 + v * 0.8 + (rnd() - 0.5) * 0.12;
    const bz = 0.7 + rnd() * 1.1 + (rnd() < 0.24 ? 1.15 : 0);
    const k2 = (CAM_Z - bz) / CAM_Z;
    const peak = new THREE.Vector3(u2 * 0.5 * viewW * k2, LOOK_Y + (0.5 - sy2) * viewH * k2, bz);
    const size = SPECIES[kind].size;
    const flap = SPECIES[kind].flap;
    const bird = {
      kind,
      tint,
      order,
      rest,
      peak,
      home: rest.clone(),
      pos: rest.clone(),
      off: new THREE.Vector3(), // pointer / click displacement on top of the scroll pose
      vel: new THREE.Vector3(),
      svx: 0,
      svy: 0,
      svz: 0,
      q: new THREE.Quaternion(),
      dir: new THREE.Vector3(1, (rnd() - 0.5) * 0.34, (rnd() - 0.5) * 0.7).normalize(),
      yaw: BASE_YAW + (rnd() - 0.5) * 0.42,
      scale: base * (size[0] + rnd() * (size[1] - size[0])),
      phase: rnd() * Math.PI * 2,
      flapSpeed: flap[0] + rnd() * (flap[1] - flap[0]),
      drift: 0.6 + rnd() * 0.9,
      bank: (rnd() - 0.5) * 0.9 + (rnd() < 0.5 ? -0.25 : 0.25),
      ax: 0,
      ay: 0,
      az: 0,
    };
    aimQuaternion(bird, ZERO, 0, bird.q);
    birds.push(bird);
  }
  return {
    birds,
    counts,
    base,
    sepR: base * 2.7,
    ptrR: base * 9,
  };
}

/* Point on the horizontal plane z = planeZ under a normalised screen point. */
function screenToWorld(nx, ny, planeZ, cam, out) {
  _ray.set(nx, ny, 0.5).unproject(cam).sub(cam.position).normalize();
  return out.copy(cam.position).addScaledVector(_ray, (planeZ - cam.position.z) / _ray.z);
}

function Swarm({ progress, pointer, click, reduced, parts }) {
  const sets = useRef([]);
  const { size, invalidate } = useThree();
  const viewH = 2 * Math.tan((30 * Math.PI) / 360) * CAM_Z;
  const viewW = viewH * (size.width / Math.max(1, size.height));
  const flockNow = useMemo(() => buildFlock(viewW, viewH), [viewW, viewH]);
  const flockRef = useRef(flockNow);
  flockRef.current = flockNow;
  const clock = useRef({ ptr: 0, kick: 0, lastClick: click.current.n, px: 0, py: 0, pvx: 0, pvy: 0, hasPtr: false });

  useMemo(() => {
    const k = parts.kinds[0];
    _pivotL.makeTranslation(k.pivotL.x, k.pivotL.y, k.pivotL.z);
    _pivotR.makeTranslation(k.pivotR.x, k.pivotR.y, k.pivotR.z);
  }, [parts]);

  // Reduced motion: one static composition, painted when the model arrives.
  useLayoutEffect(() => {
    if (!reduced || !sets.current[0]) return;
    for (const bird of flockNow.birds) writeBird(bird, 0.22, 1, sets.current);
    flush(sets.current, flockNow.counts);
    invalidate();
  }, [flockNow, reduced, invalidate]);

  useFrame((state, delta) => {
    if (reduced) return;
    const meshSets = sets.current;
    if (!meshSets[0]) return;
    const dt = Math.min(delta, 0.05);
    if (dt <= 0) return;
    const t = state.clock.elapsedTime;
    const c = clock.current;
    const { birds, counts, sepR, ptrR } = flockRef.current;
    const activeCount = birds.length;
    const cam = state.camera;

    // Direct scroll mapping: no damping, so scrolling up is the exact reverse.
    const b = Math.sin(Math.PI * clamp01(progress.current));
    c.ptr = damp(c.ptr, pointer.current.on ? 1 : 0, 9, dt);
    c.kick = damp(c.kick, 0, 2.4, dt);

    // Cursor ray → flock mid-plane, plus the cursor's own velocity wake.
    if (pointer.current.on) {
      screenToWorld(
        THREE.MathUtils.clamp(pointer.current.x, -1.3, 1.3),
        THREE.MathUtils.clamp(pointer.current.y, -1.35, 1.3),
        POINTER_Z,
        cam,
        _pl
      );
      if (c.hasPtr) {
        const tx = THREE.MathUtils.clamp((_pl.x - c.px) / dt, -5, 5);
        const ty = THREE.MathUtils.clamp((_pl.y - c.py) / dt, -5, 5);
        c.pvx = damp(c.pvx, tx, 12, dt);
        c.pvy = damp(c.pvy, ty, 12, dt);
      }
      c.px = _pl.x;
      c.py = _pl.y;
      c.hasPtr = true;
    } else {
      c.hasPtr = false;
      c.pvx = damp(c.pvx, 0, 8, dt);
      c.pvy = damp(c.pvy, 0, 8, dt);
    }
    const ptrX = _pl.x;
    const ptrY = _pl.y;
    const ptrZ = _pl.z;
    const ptrR2 = ptrR * ptrR;

    // Primary click: radial burst outward from the clicked spot.
    if (click.current.n !== c.lastClick) {
      c.lastClick = click.current.n;
      screenToWorld(click.current.x, click.current.y, POINTER_Z, cam, _pl);
      c.kick = 1;
      const kickR = ptrR * 1.9;
      for (const bird of birds) {
        const dx = bird.pos.x - _pl.x;
        const dy = bird.pos.y - _pl.y;
        const dz = bird.pos.z - _pl.z;
        const d = Math.hypot(dx, dy, dz) + 1e-3;
        if (d < kickR) {
          const imp = Math.pow(1 - d / kickR, 1.3) * 4.6;
          bird.vel.x += (dx / d) * imp;
          bird.vel.y += (dy / d) * imp + imp * 0.18;
          bird.vel.z += (dz / d) * imp * 0.8 + imp * 0.2;
        }
      }
    }

    // Pass 1 — scroll pose. Home is a pure function of progress; only the
    // reactive offset (pointer, click, separation) carries inertia, so the
    // swoop itself is 1:1 with scroll and exact in reverse.
    const wob = 1 - 0.45 * b;
    const leeway = ptrR * 1.15;
    const leeway2 = leeway * leeway;
    for (let i = 0; i < activeCount; i += 1) {
      const bd = birds[i];
      const w = t * bd.drift;
      const hx =
        bd.rest.x + (bd.peak.x - bd.rest.x) * b + Math.sin(w * 0.42 + bd.phase) * viewW * 0.02 * wob;
      const hy =
        bd.rest.y + (bd.peak.y - bd.rest.y) * b + Math.sin(w * 0.57 + bd.phase * 1.7) * viewW * 0.012 * wob;
      const hz =
        bd.rest.z + (bd.peak.z - bd.rest.z) * b + Math.cos(w * 0.36 + bd.phase * 0.6) * viewW * 0.03 * wob;
      // This frame's travel of the scroll pose: the heading leans into the
      // swoop on the way down and turns back on rewind.
      bd.svx = THREE.MathUtils.clamp((hx - bd.home.x) / dt, -9, 9);
      bd.svy = THREE.MathUtils.clamp((hy - bd.home.y) / dt, -9, 9);
      bd.svz = THREE.MathUtils.clamp((hz - bd.home.z) / dt, -9, 9);
      bd.home.set(hx, hy, hz);
      bd.ax = -SPRING * bd.off.x - DRAG * bd.vel.x;
      bd.ay = -SPRING * bd.off.y - DRAG * bd.vel.y;
      bd.az = -SPRING * bd.off.z - DRAG * bd.vel.z;
      bd.pos.set(hx + bd.off.x, hy + bd.off.y, hz + bd.off.z);
    }

    // Pass 2 — separation and light velocity alignment between neighbours.
    const alignR = sepR * 2.6;
    const alignR2 = alignR * alignR;
    for (let i = 0; i < activeCount; i += 1) {
      const a = birds[i];
      for (let j = i + 1; j < activeCount; j += 1) {
        const o = birds[j];
        const dx = o.pos.x - a.pos.x;
        const dy = o.pos.y - a.pos.y;
        const dz = o.pos.z - a.pos.z;
        const d2 = dx * dx + dy * dy + dz * dz;
        if (d2 > alignR2 || d2 < 1e-8) continue;
        const d = Math.sqrt(d2);
        if (d < sepR) {
          const push = ((1 - d / sepR) * sepR * 2.8) / d;
          a.ax -= dx * push;
          a.ay -= dy * push;
          a.az -= dz * push;
          o.ax += dx * push;
          o.ay += dy * push;
          o.az += dz * push;
        }
        const align = (1 - d / alignR) * 0.75;
        a.ax += (o.vel.x - a.vel.x) * align;
        a.ay += (o.vel.y - a.vel.y) * align;
        a.az += (o.vel.z - a.vel.z) * align;
        o.ax -= (o.vel.x - a.vel.x) * align;
        o.ay -= (o.vel.y - a.vel.y) * align;
        o.az -= (o.vel.z - a.vel.z) * align;
      }
    }

    // Pass 3 — pointer stir, integrate the offset, write body + two wings.
    let near = 0;
    const follow = 1 - Math.exp(-FOLLOW * dt);
    const boost = 1 + 0.24 * b;
    for (let i = 0; i < activeCount; i += 1) {
      const bd = birds[i];
      const p = bd.pos;
      const o = bd.off;
      const v = bd.vel;
      if (c.ptr > 0.02) {
        const dx = p.x - ptrX;
        const dy = p.y - ptrY;
        const dz = p.z - ptrZ;
        const d2 = dx * dx + dy * dy + dz * dz;
        if (d2 < ptrR2) {
          const d = Math.sqrt(d2) + 1e-3;
          const f = (1 - d / ptrR) * c.ptr;
          if (f > 0) {
            const swirl = f * 4.2;
            bd.ax += (-dy / d) * swirl + (dx / d) * f * 1.5 + c.pvx * f * 1.1;
            bd.ay += (dx / d) * swirl + (dy / d) * f * 1.5 + c.pvy * f * 1.1;
            bd.az += (dz / d) * f * 0.45;
            if (f > near) near = f;
          }
        }
      }
      v.x += bd.ax * dt;
      v.y += bd.ay * dt;
      v.z += bd.az * dt;
      o.x += v.x * dt;
      o.y += v.y * dt;
      o.z += v.z * dt;
      // Clamp the offset length so a reaction never throws a bird off stage.
      const l2 = o.x * o.x + o.y * o.y + o.z * o.z;
      if (l2 > leeway2) {
        const s = leeway / Math.sqrt(l2);
        o.x *= s;
        o.y *= s;
        o.z *= s;
      }
      p.set(bd.home.x + o.x, bd.home.y + o.y, bd.home.z + o.z);
      // Screen-space ceiling: at any depth, keep birds just below the header.
      const ceiling = LOOK_Y + TOP_TAN * (CAM_Z - p.z);
      if (p.y > ceiling) {
        p.y = ceiling;
        o.y = p.y - bd.home.y;
        if (v.y > 0) v.y = 0;
      }
      _v.set(bd.svx * SCROLL_LEAN + v.x, bd.svy * SCROLL_LEAN + v.y, bd.svz * SCROLL_LEAN + v.z);
      aimQuaternion(bd, _v, t, _q);
      bd.q.slerp(_q, follow);
      const flap =
        0.1 +
        Math.sin(t * bd.flapSpeed + bd.phase) * (0.46 + 0.1 * b) +
        near * 0.58 * Math.sin(t * 12.5 + bd.phase) +
        c.kick * 0.5 * Math.sin(t * 13 + bd.phase) +
        b * 0.16 * Math.sin(t * 6.5 + bd.phase);
      writeBird(bd, flap, boost, meshSets);
    }
    flush(meshSets, counts);
  });

  return (
    <group>
      {parts.draws.map((draw, di) => (
        <group key={SPECIES[Math.floor(di / 3)].key + "-" + COLORS[di % 3].key}>
          <instancedMesh
            ref={(node) => {
              if (!sets.current[di]) sets.current[di] = [null, null, null];
              sets.current[di][0] = node;
            }}
            args={[draw.body, draw.material, MAX_SLOT]}
            frustumCulled={false}
          />
          <instancedMesh
            ref={(node) => {
              if (!sets.current[di]) sets.current[di] = [null, null, null];
              sets.current[di][1] = node;
            }}
            args={[draw.wingL, draw.material, MAX_SLOT]}
            frustumCulled={false}
          />
          <instancedMesh
            ref={(node) => {
              if (!sets.current[di]) sets.current[di] = [null, null, null];
              sets.current[di][2] = node;
            }}
            args={[draw.wingR, draw.material, MAX_SLOT]}
            frustumCulled={false}
          />
        </group>
      ))}
    </group>
  );
}

function Flock({ progress, pointer, click, reduced }) {
  const gltf = useLoader(GLTFLoader, MODEL_URL);
  const parts = useMemo(() => {
    const scene = gltf.scene;
    const materials = COLORS.map(
      (c) => new THREE.MeshStandardMaterial({ color: c.color, roughness: c.roughness, metalness: c.metalness })
    );
    const kinds = SPECIES.map((sp) => {
      const body = scene.getObjectByName(sp.prefix + "Body");
      const wingL = scene.getObjectByName(sp.prefix + "WingL");
      const wingR = scene.getObjectByName(sp.prefix + "WingR");
      return {
        body: body.geometry,
        wingL: wingL.geometry,
        wingR: wingR.geometry,
        pivotL: wingL.position.clone(),
        pivotR: wingR.position.clone(),
      };
    });
    return {
      kinds,
      draws: kinds.flatMap((k) =>
        materials.map((material) => ({ body: k.body, wingL: k.wingL, wingR: k.wingR, material }))
      ),
    };
  }, [gltf]);
  return <Swarm progress={progress} pointer={pointer} click={click} reduced={reduced} parts={parts} />;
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

export default function HeroScene({ progress, pointer, click, reduced, active }) {
  return (
    <Canvas
      flat
      dpr={[1, 2]}
      gl={{ alpha: true, antialias: true, powerPreference: "high-performance" }}
      camera={{ fov: 30, position: [0, 0.15, CAM_Z], near: 0.1, far: 40 }}
      frameloop={reduced ? "demand" : active ? "always" : "never"}
      onCreated={({ gl, camera }) => {
        gl.setClearColor(0x000000, 0);
        camera.lookAt(0, LOOK_Y, 0);
      }}
    >
      <StudioEnvironment intensity={0.42} />
      <ambientLight intensity={0.58} />
      <directionalLight position={[4.2, 5.6, 4.4]} intensity={1.8} color="#fff4e4" />
      <Suspense fallback={null}>
        <Flock progress={progress} pointer={pointer} click={click} reduced={reduced} />
      </Suspense>
      <Scraps progress={progress} pointer={pointer} reduced={reduced} />
    </Canvas>
  );
}
