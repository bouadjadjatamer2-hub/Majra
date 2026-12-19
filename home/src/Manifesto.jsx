import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import ErrorBoundary from "./ErrorBoundary.jsx";
import { useInView } from "./hooks.js";
import { useT } from "./lang.js";
import MarkScene from "./scenes/MarkScene.jsx";

/* 01 · Manifesto — the press sheet.
 *
 * All six clauses print together, so the manifesto reads whole without any
 * interaction. Picking a clause (moving the pointer over it, tapping it,
 * keyboard focus, or the mark for the next one) inks that row, turns the
 * leaf dial 60° with springs, and pops the readout. Native scrolling only:
 * nothing is pinned and the wheel is never intercepted. Without WebGL the
 * SVG mark takes the same steps; reduced motion prints the static sheet
 * with the complete mark and no controls. */

const BLADES = 6;
/* The dial is drawn in the reference mock's 470-unit space and scaled into
 * the 224-unit viewBox, so ticks, labels and hub match the 3D leaf blades
 * (which share the same centre and radius scale in scenes/leaf.js). */
const DIAL_SCALE = 224 / 470;
const DIAL_TICKS = Array.from({ length: 60 }, (_, i) => i * 6);
const DIAL_LABELS = Array.from({ length: BLADES }, (_, i) => {
  const a = ((i * 60 + 30) * Math.PI) / 180;
  const r = 176 * DIAL_SCALE;
  return { n: String(i + 1).padStart(2, "0"), x: (Math.sin(a) * r).toFixed(2), y: (-Math.cos(a) * r).toFixed(2) };
});
const LEAF = "M0 -6 C 12 -70, 12 -150, 0 -196 C -12 -150, -12 -70, 0 -6 Z";
const LEAF_LEAD = "M0 -8 C 13 -72, 13 -150, 0 -200 C -13 -150, -13 -72, 0 -8 Z";
const pad = (n) => String(n).padStart(2, "0");

/* Marks under the blades: 60 ticks (every tenth heavy) and the rule circle. */
function DialBase() {
  return (
    <svg className="manifesto-dial dial-base" viewBox="-112 -112 224 224" aria-hidden="true" focusable="false">
      <g transform={`scale(${DIAL_SCALE})`}>
        <g className="dial-ticks">
          {DIAL_TICKS.map((angle, i) => (
            <line key={angle} y1="-223" y2={i % 10 === 0 ? "-209" : "-213"} transform={`rotate(${angle})`} />
          ))}
        </g>
        <circle className="dial-rule" r="196" />
      </g>
    </svg>
  );
}

/* Marks over the blades: 01–06 between the leaves, the active one bold ink,
 * then the ◎ hub (paper disc, ink ring, ink dot) covering the blade roots. */
function DialFace({ active = 0 }) {
  return (
    <svg className="manifesto-dial dial-face" viewBox="-112 -112 224 224" aria-hidden="true" focusable="false">
      <g className="dial-labels">
        {DIAL_LABELS.map((label, i) => (
          <text key={label.n} x={label.x} y={label.y} dy="0.35em" className={i === active ? "is-active" : undefined}>
            {label.n}
          </text>
        ))}
      </g>
      <g className="dial-hub" transform={`scale(${DIAL_SCALE})`}>
        <circle r="17" />
        <circle r="5.5" className="dial-hub__dot" />
      </g>
    </svg>
  );
}

/* SVG fallback and reduced-motion plate: same leaf silhouette, pointing up
 * for the selected clause, five ink leaves and one vermilion. */
function MarkSvg({ active = 0 }) {
  return (
    <svg className="mark-svg" viewBox="-112 -112 224 224" aria-hidden="true" focusable="false">
      <g className="mark-svg__star" style={{ transform: `rotate(${-active * 60}deg)` }}>
        <g transform={`scale(${DIAL_SCALE})`}>
          {Array.from({ length: BLADES }, (_, i) => (
            <path
              key={i}
              className={`mark-svg__blade${i === active ? " is-active" : ""}`}
              d={i === active ? LEAF_LEAD : LEAF}
              transform={`rotate(${i * 60})`}
            />
          ))}
        </g>
      </g>
    </svg>
  );
}

export default function Manifesto({ reduced }) {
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

  const sectionRef = useRef(null);
  const stageRef = useRef(null);
  const state = useRef({ step: 0, arr: 1 });
  const pointer = useRef({ x: 0, y: 0, on: false });
  const activeRef = useRef(0);
  const lastPointer = useRef({ x: -1, y: -1 });
  const [active, setActive] = useState(0);
  const inView = useInView(sectionRef, "160px 0px");
  const [failed, setFailed] = useState(false);
  const svgMark = reduced || failed;

  const choose = useCallback(
    (raw) => {
      if (reduced) return;
      const next = ((raw % BLADES) + BLADES) % BLADES;
      if (next === activeRef.current) return;
      activeRef.current = next;
      state.current.step = next;
      setActive(next);
    },
    [reduced]
  );

  /* The mark leans in and twists square as the sheet arrives; purely a
   * function of scroll position, so scrolling back up retraces it. */
  useEffect(() => {
    const section = sectionRef.current;
    if (!section) return undefined;
    if (reduced) {
      state.current.arr = 1;
      return undefined;
    }
    let raf = 0;
    const paint = () => {
      raf = 0;
      const rect = section.getBoundingClientRect();
      state.current.arr = Math.min(1, Math.max(0, (window.innerHeight - rect.top) / Math.max(1, window.innerHeight)));
    };
    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(paint);
    };
    paint();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  }, [reduced]);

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

  const classNames = [
    "chapter manifesto",
    svgMark ? "is-svg" : "",
    reduced ? "is-reduced" : "",
    !reduced && inView ? "is-live" : "",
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
      <div className="manifesto-frame">
        <i className="manifesto-crop manifesto-crop--tl" aria-hidden="true" />
        <i className="manifesto-crop manifesto-crop--tr" aria-hidden="true" />
        <i className="manifesto-crop manifesto-crop--bl" aria-hidden="true" />
        <i className="manifesto-crop manifesto-crop--br" aria-hidden="true" />

        <header className="manifesto-head" data-reveal>
          <span className="kicker">{t("home.manifestoKicker")}</span>
          <span className="manifesto-folio">{t("home.manifestoFolio")}</span>
        </header>

        <div className="manifesto-body">
          <div className="manifesto-copy">
            <h2 className="manifesto-leads" data-reveal>
              {leads.map((line, li) => (
                <span key={li} className={li === leads.length - 1 ? "is-pop" : undefined}>
                  {line}
                </span>
              ))}
            </h2>
            <span className="manifesto-rule" aria-hidden="true" data-reveal />

            <ol className="manifesto-list">
              {clauses.map((clause, ci) => {
                const on = reduced || ci === active;
                const inner = (
                  <>
                    <span className="manifesto-index" aria-hidden="true">
                      {pad(ci + 1)}
                    </span>
                    <span className="manifesto-clause">{clause}</span>
                  </>
                );
                return (
                  <li
                    key={ci}
                    /* Selection is a data attribute, never a class: React must
                     * not rewrite the className that holds the reveal's is-in. */
                    className="manifesto-row"
                    data-active={!reduced && on ? "" : undefined}
                    data-reveal
                    style={{ "--ri": ci }}
                  >
                    {reduced ? (
                      <div className="manifesto-row__in">{inner}</div>
                    ) : (
                      <button
                        type="button"
                        className="manifesto-row__in"
                        onClick={() => choose(ci)}
                        onPointerMove={(event) => {
                          /* Hover only on real mouse travel: rows sliding under a
                           * still pointer while the page scrolls must not re-pick. */
                          if (event.pointerType && event.pointerType !== "mouse") return;
                          const lp = lastPointer.current;
                          if (event.clientX === lp.x && event.clientY === lp.y) return;
                          lp.x = event.clientX;
                          lp.y = event.clientY;
                          choose(ci);
                        }}
                        onFocus={() => choose(ci)}
                        aria-pressed={on}
                      >
                        {inner}
                      </button>
                    )}
                  </li>
                );
              })}
            </ol>
          </div>

          <div className="manifesto-art" data-reveal>
            <div className="mark-stage" ref={stageRef}>
              <DialBase />
              {reduced ? (
                <MarkSvg active={0} />
              ) : svgMark ? (
                <MarkSvg active={active} />
              ) : (
                <div className="mark-canvas">
                  <ErrorBoundary fallback={null} onError={() => setFailed(true)}>
                    <MarkScene state={state} pointer={pointer} active={inView} />
                  </ErrorBoundary>
                </div>
              )}
              <DialFace active={reduced ? -1 : active} />
              {!reduced && (
                <button
                  type="button"
                  className="mark-hit"
                  onClick={() => choose(activeRef.current + 1)}
                  aria-label={t("home.manifestoMark")}
                />
              )}
            </div>

            <p className="manifesto-figcap">
              <b>{t("manifesto.fig")}</b>
              <br />
              {t("manifesto.figNote")}
            </p>

            {!reduced && (
              <>
                <div className="manifesto-meter" aria-hidden="true">
                  {clauses.map((_, ci) => (
                    <span
                      key={ci}
                      className={`manifesto-tick${ci === active ? " is-active" : ""}${ci <= active ? " is-done" : ""}`}
                    />
                  ))}
                </div>
                <div className="manifesto-readout" aria-hidden="true">
                  <span className="manifesto-readout__count">
                    <b key={active}>{pad(active + 1)}</b>
                    <span>/ {pad(BLADES)}</span>
                  </span>
                  <span className="manifesto-readout__tag" key={`tag-${active}`}>
                    {blades[active]}
                  </span>
                </div>
                <p className="manifesto-status" role="status" aria-live="polite">
                  {`${t("home.manifestoClauseOf")} ${pad(active + 1)} / ${pad(BLADES)} — ${clauses[active]}`}
                </p>
              </>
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
    </section>
  );
}
