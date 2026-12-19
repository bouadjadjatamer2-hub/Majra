import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import ErrorBoundary from "./ErrorBoundary.jsx";
import { clamp01, useInView } from "./hooks.js";
import { useT } from "./lang.js";
import MarkScene from "./scenes/MarkScene.jsx";

/* 01 · Manifesto — six clauses, one at a time.
 *
 * The logo is a six-blade vermilion asterisk turned into a press dial. On
 * desktop the stage pins for a short travel (6 × 44px): each wheel notch is
 * taken over here and steps exactly one clause — the clause stamps in, one
 * blade prints, the star snaps 60°. One gesture is one clause, none is spent
 * scrolling through dead pin; the tick past the last clause, or back past the
 * first, is handed straight to the page. Scroll position still maps to the
 * same six bands, so anchors and scrolling backwards walk the poses in
 * reverse. Below 1024px the deck steps by its own controls (mark, arrows,
 * ticks). For reduced motion the section is a static broadsheet. Without
 * WebGL the SVG star turns and prints on the same steps. */

const BLADES = 6;
/* Blades in the order the 3D star draws them, mirrored for SVG's y-down
 * coordinates: blade 0 starts up-left and turns clockwise onto 12 o'clock. */
const SVG_ANGLES = [210, 150, 90, 30, 330, 270];
const DIAL_TICKS = Array.from({ length: 60 }, (_, i) => i * 6);
const pad = (n) => String(n).padStart(2, "0");

function Dial() {
  return (
    <svg className="manifesto-dial" viewBox="-112 -112 224 224" aria-hidden="true" focusable="false">
      <circle className="dial-rule" r="97" />
      <circle className="dial-spin" r="91" />
      <g className="dial-ticks">
        {DIAL_TICKS.map((angle, i) => {
          const major = i % 5 === 0;
          return (
            <line
              key={angle}
              x1="99.5"
              x2={major ? 106.5 : 103.5}
              y1="0"
              y2="0"
              transform={`rotate(${angle})`}
            />
          );
        })}
      </g>
      <path className="dial-notch" d="M0 -98.5 L-5.2 -108 L5.2 -108 Z" />
    </svg>
  );
}

function MarkSvg({ complete = false, turn = 0, lit = 0 }) {
  return (
    <svg className="mark-svg" viewBox="-112 -112 224 224" aria-hidden="true" focusable="false">
      <g className="mark-svg__star" style={complete ? undefined : { transform: `rotate(${turn}deg)` }}>
        <g className="mark-svg__ghost">
          {SVG_ANGLES.map((angle) => (
            <line key={angle} x1="7" y1="0" x2="87" y2="0" transform={`rotate(${angle})`} />
          ))}
        </g>
        <g className="mark-svg__lit">
          {SVG_ANGLES.map((angle, i) => (
            <line
              key={angle}
              x1="7"
              y1="0"
              x2="87"
              y2="0"
              transform={`rotate(${angle})`}
              pathLength="1"
              style={{ "--b": complete || lit > i ? 1 : 0 }}
            />
          ))}
        </g>
        <circle className="mark-svg__ring" r="51.4" pathLength="100" transform="rotate(43)" />
      </g>
      <circle className="mark-svg__hub" r="7.6" />
    </svg>
  );
}

export default function Manifesto({ reduced, onSeek }) {
  const t = useT();
  const clauses = useMemo(() => {
    const list = t("home.manifestoClauses");
    return Array.isArray(list) ? list : [t("home.manifesto")];
  }, [t]);
  const blades = useMemo(() => {
    const list = t("home.manifestoBlades");
    return Array.isArray(list) && list.length === BLADES ? list : clauses.map(() => "");
  }, [t, clauses]);
  const leads = useMemo(() => {
    const list = t("manifesto.leads");
    return Array.isArray(list) && list.length ? list : [t("standards.title")];
  }, [t]);
  const bodies = useMemo(() => {
    const list = t("manifesto.bodies");
    return Array.isArray(list) && list.length === clauses.length ? list : clauses;
  }, [t, clauses]);

  const sectionRef = useRef(null);
  const pinRef = useRef(null);
  const stageRef = useRef(null);
  const state = useRef({ step: 0, arr: 0 });
  const pointer = useRef({ x: 0, y: 0, on: false });
  const activeRef = useRef(0);
  const busyRef = useRef(0); // ignore scroll-derived steps while our own seek settles
  const engagedRef = useRef(false); // the deck owns wheel input
  const gestureRef = useRef({ last: 0, until: 0, fired: false, dir: 0, acc: 0 });
  const [active, setActive] = useState(0);
  const [rev, setRev] = useState(false);
  const inView = useInView(sectionRef, "160px 0px");
  const [failed, setFailed] = useState(false);
  const svgMark = reduced || failed;

  const applyStep = useCallback((idx, direction) => {
    const next = Math.max(0, Math.min(BLADES - 1, idx));
    const prev = activeRef.current;
    if (next === prev) return;
    activeRef.current = next;
    state.current.step = next;
    setActive(next);
    setRev(direction ? direction < 0 : next < prev);
  }, []);

  /* Scroll and wheel → step. Pinned desktop: the section spans one screen
   * plus a short travel (`--m-step` × 6). A wheel notch is taken over here
   * and steps exactly one clause — one trackpad gesture is one clause — then
   * the page glides to that clause's band; the tick past either end falls
   * through to normal scrolling. Scroll position stays the source of truth
   * for anchors, scrollbar drags, keyboard scrolling and reverse travel. */
  useEffect(() => {
    const section = sectionRef.current;
    const pin = pinRef.current;
    if (!section || !pin) return undefined;
    if (reduced) {
      state.current.step = activeRef.current;
      state.current.arr = 1;
      return undefined;
    }
    const desktop = window.matchMedia("(min-width: 1024px)");
    const ENTER = 140;
    let raf = 0;
    const geom = () => {
      const vh = window.innerHeight;
      const secTop = section.getBoundingClientRect().top + window.scrollY;
      const travel = Math.max(1, section.offsetHeight - pin.offsetHeight);
      return { vh, secTop, travel, y: window.scrollY, step: travel / BLADES };
    };
    const paint = () => {
      raf = 0;
      const rect = section.getBoundingClientRect();
      const { vh, secTop, travel, y, step } = geom();
      state.current.arr = clamp01((vh - rect.top) / Math.max(1, vh));
      if (!desktop.matches || window.getComputedStyle(pin).position !== "sticky") return;
      if (y < secTop - ENTER || y > secTop + travel + ENTER) engagedRef.current = false;
      if (performance.now() < busyRef.current) return;
      if (y <= secTop) applyStep(0, -1);
      else if (y >= secTop + travel) applyStep(BLADES - 1, 1);
      else applyStep(Math.round((y - secTop) / step - 0.5));
    };
    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(paint);
    };
    const onWheel = (event) => {
      if (!desktop.matches || event.ctrlKey || window.getComputedStyle(pin).position !== "sticky") return;
      const g = geom();
      if (g.y < g.secTop - ENTER || g.y > g.secTop + g.travel + ENTER) {
        engagedRef.current = false;
        return;
      }
      const raw = event.deltaY * (event.deltaMode === 1 ? 32 : event.deltaMode === 2 ? g.vh : 1);
      if (!raw) return;
      const dir = raw > 0 ? 1 : -1;
      const cur = activeRef.current;
      let next = -1;
      if (dir > 0) next = !engagedRef.current && g.y < g.secTop ? 0 : cur < BLADES - 1 ? cur + 1 : -1;
      else next = !engagedRef.current && g.y > g.secTop + g.travel ? BLADES - 1 : cur > 0 ? cur - 1 : -1;
      if (next < 0) {
        engagedRef.current = false;
        return;
      }
      event.preventDefault();
      event.stopImmediatePropagation();
      const now = performance.now();
      const gs = gestureRef.current;
      const notch = Math.abs(raw) >= 50;
      if (now - gs.last > 150 || dir !== gs.dir) {
        gs.dir = dir;
        gs.acc = 0;
        gs.fired = false;
      }
      gs.last = now;
      if (now < gs.until) return;
      if (!notch) {
        if (gs.fired) return;
        gs.acc += raw;
        if (Math.abs(gs.acc) < 24) return;
      }
      gs.fired = true;
      gs.until = now + (notch ? 80 : 360);
      engagedRef.current = true;
      applyStep(next, dir);
      busyRef.current = now + 560;
      const target = g.secTop + (next + 0.5) * g.step;
      if (onSeek) onSeek(target);
      else window.scrollTo({ top: target, behavior: "smooth" });
    };
    paint();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    window.addEventListener("wheel", onWheel, { passive: false, capture: true });
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(onScroll);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
      window.removeEventListener("wheel", onWheel, { capture: true });
    };
  }, [reduced, applyStep, onSeek]);

  const goTo = useCallback(
    (raw) => {
      if (reduced) return;
      const target = ((raw % BLADES) + BLADES) % BLADES;
      const prev = activeRef.current;
      if (target === prev) return;
      const section = sectionRef.current;
      const pin = pinRef.current;
      const pinned = pin && window.getComputedStyle(pin).position === "sticky";
      applyStep(target, target > prev ? 1 : -1);
      if (pinned && section) {
        const travel = Math.max(1, section.offsetHeight - pin.offsetHeight);
        const top = section.getBoundingClientRect().top + window.scrollY + ((target + 0.5) / BLADES) * travel;
        busyRef.current = performance.now() + 620;
        engagedRef.current = false;
        if (onSeek) onSeek(top);
        else window.scrollTo({ top, behavior: "smooth" });
      }
    },
    [reduced, onSeek, applyStep]
  );

  const onMarkClick = () => goTo(activeRef.current + 1);

  const onPointerMove = (event) => {
    if (reduced || failed || !stageRef.current) return;
    const rect = stageRef.current.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    pointer.current.x = Math.max(-1, Math.min(1, ((event.clientX - rect.left) / rect.width - 0.5) * 2));
    pointer.current.y = Math.max(-1, Math.min(1, ((event.clientY - rect.top) / rect.height - 0.5) * 2));
    pointer.current.on = true;
  };
  const onPointerLeave = () => {
    pointer.current.on = false;
  };

  const shown = reduced ? BLADES - 1 : active;
  const classNames = [
    "chapter manifesto",
    svgMark ? "is-svg" : "",
    reduced ? "is-reduced" : "",
    !reduced && inView ? "is-live" : "",
    !reduced && rev ? "is-rev" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <section
      className={classNames}
      id="manifesto"
      ref={sectionRef}
      style={reduced ? undefined : { "--turn": active }}
      onPointerMove={onPointerMove}
      onPointerLeave={onPointerLeave}
    >
      <div className="manifesto-pin" ref={pinRef}>
        <div className="manifesto-frame">
          <i className="manifesto-crop manifesto-crop--tl" aria-hidden="true" />
          <i className="manifesto-crop manifesto-crop--tr" aria-hidden="true" />
          <i className="manifesto-crop manifesto-crop--bl" aria-hidden="true" />
          <i className="manifesto-crop manifesto-crop--br" aria-hidden="true" />

          <header className="manifesto-head">
            <span className="kicker">{t("home.manifestoKicker")}</span>
            <span className="manifesto-folio">{t("home.manifestoFolio")}</span>
          </header>

          <div className="manifesto-body">
            <div className="manifesto-copy">
              <h2 className="manifesto-leads">
                {leads.map((line, li) => (
                  <span key={li} className={li === leads.length - 1 ? "is-pop" : undefined}>
                    {line}
                  </span>
                ))}
              </h2>
              <span className="manifesto-rule" aria-hidden="true" />
              <ol className="manifesto-list">
                {clauses.map((clause, ci) => {
                  const on = reduced || ci === active;
                  return (
                    <li
                      className={`manifesto-clause${on ? " is-active" : ""}`}
                      key={ci}
                      aria-hidden={!reduced && !on ? "true" : undefined}
                    >
                      <span className="manifesto-index" aria-hidden="true">
                        {pad(ci + 1)}
                      </span>
                      <div className="manifesto-clause__body">
                        {blades[ci] ? <h3 className="manifesto-title">{blades[ci]}</h3> : null}
                        <p className="manifesto-line">
                          {bodies[ci]
                            .split(/\s+/)
                            .filter(Boolean)
                            .map((word, wi) => (
                              <span key={wi}>
                                {wi > 0 ? " " : null}
                                <span className="w" style={{ "--wi": wi }}>
                                  {word}
                                </span>
                              </span>
                            ))}
                        </p>
                      </div>
                    </li>
                  );
                })}
              </ol>

              {!reduced && (
                <div className="manifesto-controls">
                  <button
                    type="button"
                    className="manifesto-nav"
                    onClick={() => goTo(active - 1)}
                    disabled={active === 0}
                    aria-label={t("home.manifestoPrev")}
                  >
                    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
                      <path
                        d="M14.5 6.5 9 12l5.5 5.5"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.6"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                      />
                    </svg>
                  </button>
                  <button
                    type="button"
                    className="manifesto-nav manifesto-nav--next"
                    onClick={() => goTo(active + 1)}
                    disabled={active === BLADES - 1}
                    aria-label={t("home.manifestoNext")}
                  >
                    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
                      <path
                        d="M9.5 6.5 15 12l-5.5 5.5"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.6"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                      />
                    </svg>
                  </button>
                  <p className="manifesto-hint">
                    <span className="manifesto-hint__wheel">{t("home.manifestoHint")}</span>
                    <span className="manifesto-hint__touch">{t("home.manifestoHintTap")}</span>
                  </p>
                </div>
              )}
            </div>

            <div className="manifesto-art">
              <div className="mark-stage" ref={stageRef}>
                <Dial />
                {reduced ? (
                  <MarkSvg complete />
                ) : svgMark ? (
                  <MarkSvg turn={60 * (active + 1)} lit={active + 1} />
                ) : (
                  <ErrorBoundary fallback={null} onError={() => setFailed(true)}>
                    <MarkScene state={state} pointer={pointer} active={inView} />
                  </ErrorBoundary>
                )}
                {!reduced && (
                  <button
                    type="button"
                    className="mark-hit"
                    onClick={onMarkClick}
                    aria-label={t("home.manifestoMark")}
                  />
                )}
              </div>

              <p className="manifesto-figcap">
                <b>{t("manifesto.fig")}</b>
                <br />
                {t("manifesto.figNote")}
              </p>

              {reduced ? (
                <div className="manifesto-meter" aria-hidden="true">
                  {clauses.map((_, ci) => (
                    <span className="manifesto-tick is-done" key={ci} />
                  ))}
                </div>
              ) : (
                <div className="manifesto-meter">
                  {clauses.map((clause, ci) => (
                    <button
                      key={ci}
                      type="button"
                      className={`manifesto-tick${ci === active ? " is-active" : ""}${ci < active ? " is-done" : ""}`}
                      onClick={() => goTo(ci)}
                      aria-label={`${pad(ci + 1)} — ${clause}`}
                      aria-current={ci === active ? "step" : undefined}
                    />
                  ))}
                </div>
              )}

              <div className="manifesto-readout">
                <span className="manifesto-readout__count">
                  <b key={shown}>{pad(shown + 1)}</b>
                  <span>/ {pad(BLADES)}</span>
                </span>
                <span className="manifesto-readout__tag">{blades[shown]}</span>
              </div>

              {!reduced && (
                <p className="manifesto-status" role="status" aria-live="polite">
                  {`${t("home.manifestoClauseOf")} ${pad(active + 1)} / ${pad(BLADES)} — ${clauses[active]}`}
                </p>
              )}
            </div>
          </div>

          <a className="manifesto-next" href="#apps">
            <span className="manifesto-next__left">
              <span className="manifesto-next__k">{t("next.label")}</span>
              <span className="manifesto-next__title">
                {t("apps.kicker")}. <em>{t("apps.title")}</em>
              </span>
            </span>
            <span className="manifesto-next__keep">{t("next.keep")} ↓</span>
          </a>
        </div>
      </div>
    </section>
  );
}
