import { useEffect, useMemo, useRef, useState } from "react";
import ErrorBoundary from "./ErrorBoundary.jsx";
import { clamp01, useInView } from "./hooks.js";
import { useT } from "./lang.js";
import MarkScene from "./scenes/MarkScene.jsx";

/* 01 · Manifesto — a print broadsheet that pins while it is read.
 *
 * The logo is a six-blade vermilion asterisk. Here each blade carries one
 * clause of the manifesto: as the pinned stage is read, the copy lights up
 * clause by clause, that clause's blade prints outward from the cream hub,
 * and the star turns 60° so the finished blade lands under the top
 * registration notch. Six clauses make exactly one full revolution, then
 * the vermilion catalog pushes the stage on. Every pose is a pure function
 * of scroll position (no time-based easing on the pose), so scrolling back
 * up retraces the same frames.
 *
 * Below 1024px the stage is not pinned: the copy comes first and the dial
 * follows as the payoff, still driven by the same scroll progress. For
 * reduced motion the stage is a static composition (SVG mark, full copy, no
 * rotation, no pin); without WebGL the SVG prints the blades instead. */

const BLADES = 6;
const smooth = (t) => t * t * (3 - 2 * t);

function buildRanges(clauses) {
  const weights = clauses.map((clause) => Math.max(6, clause.replace(/\s+/g, " ").trim().length));
  const total = weights.reduce((sum, w) => sum + w, 0) || 1;
  let acc = 0;
  return weights.map((w) => {
    const a = acc / total;
    acc += w;
    return [a, acc / total];
  });
}

/* Same final angles as the 3D mark after one full turn: every blade i ends
 * 60° further round, with blade 5 under the top registration notch. */
const SVG_ANGLES = [150, 210, 270, 330, 30, 90];
const DIAL_TICKS = Array.from({ length: 60 }, (_, i) => i * 6);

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

function MarkSvg({ complete }) {
  return (
    <svg className="mark-svg" viewBox="-112 -112 224 224" aria-hidden="true" focusable="false">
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
            style={{ "--b": complete ? 1 : `var(--b${i}, 0)` }}
          />
        ))}
      </g>
      <circle className="mark-svg__ring" r="51.4" pathLength="100" transform="rotate(43)" />
      <circle className="mark-svg__hub" r="9.3" />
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
  const ranges = useMemo(() => buildRanges(clauses), [clauses]);

  const sectionRef = useRef(null);
  const pinRef = useRef(null);
  const stageRef = useRef(null);
  const numRef = useRef(null);
  const tagRef = useRef(null);
  const state = useRef({ q: 0, arr: 0 });
  const pointer = useRef({ x: 0, y: 0, on: false });
  const active = useInView(sectionRef, "160px 0px");
  const [failed, setFailed] = useState(false);
  const svgMark = reduced || failed;

  useEffect(() => {
    const section = sectionRef.current;
    const pin = pinRef.current;
    if (!section || !pin) return undefined;
    if (reduced) {
      section.classList.remove("is-live");
      ["--q", "--arr", ...Array.from({ length: BLADES }, (_, i) => `--b${i}`)].forEach((name) =>
        section.style.removeProperty(name)
      );
      state.current.q = 1;
      state.current.arr = 1;
      return undefined;
    }

    const clauseEls = Array.from(section.querySelectorAll(".manifesto-clause"));
    const words = [];
    ranges.forEach(([a, b], ci) => {
      const els = clauseEls[ci] ? Array.from(clauseEls[ci].querySelectorAll(".w")) : [];
      const total = els.reduce((sum, el) => sum + el.textContent.length, 0) || 1;
      let acc = 0;
      els.forEach((el) => {
        words.push([el, a + (acc / total) * (b - a)]);
        acc += el.textContent.length;
      });
    });

    let raf = 0;
    let lastNum = "";
    let lastTag = "";
    let lastActive = -1;

    const paint = () => {
      raf = 0;
      const vh = window.innerHeight;
      const rect = section.getBoundingClientRect();
      const pinned = window.getComputedStyle(pin).position === "sticky";
      let q;
      let arr;
      if (pinned) {
        const travel = Math.max(1, section.offsetHeight - pin.offsetHeight);
        const p = clamp01(-rect.top / travel);
        q = clamp01((p - 0.025) / 0.895);
        arr = clamp01(1 - rect.top / Math.max(1, vh));
      } else {
        arr = clamp01((vh - rect.top) / Math.max(1, vh));
        const h = rect.height;
        const start = vh * 0.84;
        const end = vh * 0.36 - h;
        q = clamp01((start - rect.top) / Math.max(1, start - end));
      }
      state.current.q = q;
      state.current.arr = arr;

      section.classList.add("is-live");
      section.style.setProperty("--q", q.toFixed(4));
      section.style.setProperty("--arr", arr.toFixed(4));

      let activeIdx = BLADES - 1;
      for (let i = 0; i < ranges.length; i += 1) {
        const [a, b] = ranges[i];
        const bi = smooth(clamp01((q - a) / Math.max(1e-4, b - a)));
        section.style.setProperty(`--b${i}`, bi.toFixed(4));
        const el = clauseEls[i];
        if (!el) continue;
        if (q < b && activeIdx === BLADES - 1) activeIdx = Math.min(i, BLADES - 1);
        el.classList.toggle("is-done", bi >= 0.999);
      }
      if (activeIdx !== lastActive) {
        lastActive = activeIdx;
        clauseEls.forEach((el, i) => el.classList.toggle("is-active", i === activeIdx));
      }

      for (let w = 0; w < words.length; w += 1) {
        const [el, threshold] = words[w];
        el.classList.toggle("is-lit", q >= threshold);
      }

      const num = String(activeIdx + 1).padStart(2, "0");
      if (num !== lastNum && numRef.current) {
        lastNum = num;
        numRef.current.textContent = num;
      }
      const tag = blades[activeIdx] || "";
      if (tag !== lastTag && tagRef.current) {
        lastTag = tag;
        tagRef.current.textContent = tag;
      }
    };

    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(paint);
    };
    paint();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(onScroll);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  }, [reduced, ranges, blades]);

  const onPointerMove = (event) => {
    if (reduced || failed || !stageRef.current) return;
    const rect = stageRef.current.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const x = ((event.clientX - rect.left) / rect.width - 0.5) * 2;
    const y = ((event.clientY - rect.top) / rect.height - 0.5) * 2;
    pointer.current.x = Math.max(-1, Math.min(1, x));
    pointer.current.y = Math.max(-1, Math.min(1, y));
    pointer.current.on = true;
  };
  const onPointerLeave = () => {
    pointer.current.on = false;
  };

  return (
    <section
      className={`chapter manifesto${svgMark ? " is-svg" : ""}${reduced ? " is-reduced" : ""}`}
      id="manifesto"
      ref={sectionRef}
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
            <ol className="manifesto-list">
              {clauses.map((clause, ci) => (
                <li className="manifesto-clause" key={ci}>
                  <span className="manifesto-index" aria-hidden="true">
                    {String(ci + 1).padStart(2, "0")}
                  </span>
                  <p className="manifesto-line">
                    {clause
                      .split(/\s+/)
                      .filter(Boolean)
                      .map((word, wi) => (
                        <span key={wi}>
                          {wi > 0 ? " " : null}
                          <span className="w">{word}</span>
                        </span>
                      ))}
                  </p>
                </li>
              ))}
            </ol>

            <div className="manifesto-art" aria-hidden="true">
              <div className="mark-stage" ref={stageRef}>
                <Dial />
                {svgMark ? (
                  <MarkSvg complete={reduced} />
                ) : (
                  <ErrorBoundary fallback={null} onError={() => setFailed(true)}>
                    <MarkScene state={state} pointer={pointer} ranges={ranges} active={active} />
                  </ErrorBoundary>
                )}
              </div>

              <div className="manifesto-meter">
                {clauses.map((_, ci) => (
                  <span key={ci} style={{ "--b": reduced ? 1 : `var(--b${ci}, 0)` }} />
                ))}
              </div>

              <div className="manifesto-readout">
                <span className="manifesto-readout__count">
                  <b ref={numRef}>{reduced ? "06" : "01"}</b>
                  <span>/ {String(clauses.length).padStart(2, "0")}</span>
                </span>
                <span className="manifesto-readout__tag" ref={tagRef}>
                  {blades[reduced ? BLADES - 1 : 0]}
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
