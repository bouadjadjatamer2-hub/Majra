import { useCallback, useEffect, useRef, useState } from "react";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import ErrorBoundary from "./ErrorBoundary.jsx";
import { useInView } from "./hooks.js";
import { useT } from "./lang.js";
import HeroScene from "./scenes/HeroScene.jsx";

gsap.registerPlugin(ScrollTrigger);

const clamp01 = (value) => Math.min(1, Math.max(0, value));
const smooth = (a, b, value) => {
  const t = clamp01((value - a) / (b - a));
  return t * t * (3 - 2 * t);
};

export default function Hero({ reduced }) {
  const t = useT();
  const stageRef = useRef(null);
  const sectionRef = useRef(null);
  const canvasRef = useRef(null);
  const progress = useRef(0);
  const cleared = useRef(false);
  const pointer = useRef({ x: 0, y: 0, on: false });
  const click = useRef({ x: 0, y: 0, n: 0 });
  const active = useInView(stageRef, "80px 0px");
  const [failed, setFailed] = useState(false);

  /* Scroll choreography. The hero is not pinned: the stage is exactly the
   * hero, and ScrollTrigger tracks it from the top of the page until it has
   * scrolled fully out. onUpdate maps raw progress p (0..1) straight to CSS
   * vars, with no easing over time, so scrolling up retraces the same frames
   * and the next section starts rising from the first wheel tick:
   *   --split       0→1  the two title lines fly off to opposite sides in 3D
   *   --line-fade   1→0  titles dissolve as they fly out
   *   --chrome-fade 1→0  eyebrow, key and foot copy clear first
   * The canvas reads the same p and plays the swarm's swoop as a pure function
   * of scroll, back at rest by the time the hero has left. */
  useEffect(() => {
    const el = sectionRef.current;
    if (reduced) {
      progress.current = 0;
      cleared.current = false;
      if (el) {
        el.style.setProperty("--split", "0");
        el.style.setProperty("--line-fade", "1");
        el.style.setProperty("--chrome-fade", "1");
        el.classList.remove("is-cleared");
      }
      return undefined;
    }
    const apply = (p) => {
      progress.current = p;
      if (!el) return;
      const split = smooth(0.0, 0.55, p);
      const fade = 1 - smooth(0.42, 0.85, split);
      el.style.setProperty("--split", split.toFixed(4));
      el.style.setProperty("--line-fade", fade.toFixed(4));
      el.style.setProperty("--chrome-fade", (1 - smooth(0.0, 0.22, p)).toFixed(4));
      // Once every line has faded, take the copy out of the tab order too.
      const gone = fade <= 0.001;
      if (gone !== cleared.current) {
        cleared.current = gone;
        el.classList.toggle("is-cleared", gone);
      }
    };
    apply(0);
    const trigger = ScrollTrigger.create({
      trigger: stageRef.current,
      start: "top top",
      end: "bottom top",
      onUpdate: (self) => apply(self.progress),
      onRefresh: (self) => apply(self.progress),
    });
    // Language swaps change the stage height; re-measure the pin range.
    const refresh = () => ScrollTrigger.refresh();
    window.addEventListener("asraab:lang", refresh);
    return () => {
      trigger.kill();
      window.removeEventListener("asraab:lang", refresh);
    };
  }, [reduced]);

  const ndcOf = useCallback((event) => {
    const rect = canvasRef.current.getBoundingClientRect();
    return {
      x: ((event.clientX - rect.left) / rect.width - 0.5) * 2,
      y: 1 - ((event.clientY - rect.top) / rect.height) * 2,
    };
  }, []);

  const onPointerMove = useCallback(
    (event) => {
      const p = ndcOf(event);
      pointer.current.x = p.x;
      pointer.current.y = p.y;
      pointer.current.on = true;
    },
    [ndcOf]
  );

  const onPointerLeave = useCallback(() => {
    pointer.current.on = false;
  }, []);

  // A finger that lifts has left the stage even though no pointerleave fires.
  const onPointerEnd = useCallback((event) => {
    if (event.pointerType !== "mouse") pointer.current.on = false;
  }, []);

  const onPointerDown = useCallback(
    (event) => {
      if (reduced || event.button !== 0) return;
      if (event.target.closest?.("a, button, input, select, textarea, label, [role='button']")) return;
      const p = ndcOf(event);
      click.current = { x: p.x, y: p.y, n: click.current.n + 1 };
    },
    [ndcOf, reduced]
  );

  return (
    <div className="hero-stage" ref={stageRef}>
      <section
        className="hero"
        ref={sectionRef}
        onPointerMove={onPointerMove}
        onPointerLeave={onPointerLeave}
        onPointerUp={onPointerEnd}
        onPointerCancel={onPointerEnd}
        onPointerDown={onPointerDown}
      >
        <div className={`hero-canvas${failed ? " is-fallback" : ""}`} data-scene="swarm" aria-hidden="true" ref={canvasRef}>
          <ErrorBoundary fallback={null} onError={() => setFailed(true)}>
            <HeroScene progress={progress} pointer={pointer} click={click} reduced={reduced} active={active} />
          </ErrorBoundary>
          <div className="scene-fallback">
            <img src="assets/img/hero-flock.png?v=4" alt="" width="2880" height="1800" decoding="async" />
          </div>
        </div>
        <div className="hero-inner">
          <div className="hero-top">
            <p className="hero-tag">
              <span className="dot" />
              <span>{t("home.eyebrow")}</span>
            </p>
            <p className="hero-note">{t("home.aside")}</p>
          </div>

          <div className="hero-main">
            <h1 className="hero-title" aria-label={`${t("home.title1")} ${t("home.title2")}`}>
              <span className="hero-line">
                <span className="hero-line__in">{t("home.title1")}</span>
              </span>
              <span className="hero-line hero-line--offset">
                <span className="hero-line__in">{t("home.title2")}</span>
              </span>
            </h1>
            <p className="hero-key">
              <span className="hero-key__dot" aria-hidden="true" />
              <span>{t("home.spec")}</span>
            </p>
          </div>

          <div className="hero-foot">
            <div className="hero-actions">
              <a className="cta-link" href="#apps">
                <span>{t("home.ctaApps")}</span>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
                  <path d="M5 12h14M13 6l6 6-6 6" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
              </a>
              <a className="text-link" href="https://github.com/bouadjadjatamer2-hub/Majra" target="_blank" rel="noopener">
                {t("home.ctaGithub")}
              </a>
            </div>
            <p className="hero-lede">{t("home.lede")}</p>
            <dl className="hero-meta">
              <div>
                <dt>{t("home.metaLabel1")}</dt>
                <dd>Majra 2.0.4</dd>
              </div>
              <div>
                <dt>{t("home.metaLabel2")}</dt>
                <dd>Windows 10 / 11</dd>
              </div>
              <div>
                <dt>{t("home.metaLabel3")}</dt>
                <dd>MIT</dd>
              </div>
            </dl>
          </div>
        </div>
      </section>
    </div>
  );
}
