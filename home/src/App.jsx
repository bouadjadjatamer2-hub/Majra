import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Lenis from "lenis";
import { LangContext, translate, useT } from "./lang.js";
import { useReducedMotion, useInView } from "./hooks.js";
import Hero from "./Hero.jsx";
import Manifesto from "./Manifesto.jsx";
import ErrorBoundary from "./ErrorBoundary.jsx";
import { CtaStage } from "./scenes/Decor.jsx";
import CratesScene from "./scenes/Crates.jsx";

const SECTION_IDS = ["manifesto", "apps", "standards", "how", "about", "download"];
const RAIL = [
  { id: "manifesto", key: "home.manifestoKicker" },
  { id: "apps", key: "apps.kicker" },
  { id: "standards", key: "standards.kicker" },
  { id: "how", key: "how.kicker" },
  { id: "about", key: "about.kicker" },
  { id: "download", key: "home.ctaKicker" },
];
const REPO_MAJRA = "https://github.com/bouadjadjatamer2-hub/Majra";
const REPO_DROID = "https://github.com/bouadjadjatamer2-hub/DroidCrate";
const MAJRA_SETUP =
  "https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v2.0.4/Majra_2.0.4_x64-setup.exe";

function ArrowUpRight({ strokeWidth = 1.6 }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={strokeWidth} aria-hidden="true">
      <path d="M7 17 17 7M9 7h8v8" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function DownloadIcon() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <path d="M12 4v12m0 0 5-5m-5 5-5-5M5 20h14" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function GithubMark() {
  return (
    <svg className="repo-mark" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12" />
    </svg>
  );
}

function HowSteps() {
  const t = useT();
  const steps = [
    ["how.s1t", "how.s1b"],
    ["how.s2t", "how.s2b"],
    ["how.s3t", "how.s3b"],
  ];
  const listRef = useRef(null);
  const [active, setActive] = useState(0);

  useEffect(() => {
    const root = listRef.current;
    if (!root || typeof IntersectionObserver === "undefined") return;
    const nodes = Array.from(root.querySelectorAll(".step"));
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) return;
          const index = nodes.indexOf(entry.target);
          if (index >= 0) setActive(index);
        });
      },
      { rootMargin: "-46% 0px -46% 0px" }
    );
    nodes.forEach((node) => observer.observe(node));
    return () => observer.disconnect();
  }, []);

  return (
    <div className="chapter-inner how-board">
      <header className="chapter-head how-head">
        <div className="how-head__title">
          <span className="kicker" data-reveal>
            {t("how.kicker")}
          </span>
          <h2 className="h2" data-reveal>
            {t("how.title")}
          </h2>
        </div>
        <p className="how-count" aria-hidden="true">
          <span className="how-count__num">{String(active + 1).padStart(2, "0")}</span>
          <span className="how-count__total">/ 03</span>
        </p>
      </header>
      <ol className="steps" ref={listRef}>
        {steps.map(([title, body], index) => (
          <li
            key={title}
            className={`step${active === index ? " is-active" : ""}`}
            onPointerEnter={() => setActive(index)}
          >
            <h3>{t(title)}</h3>
            <p>{t(body)}</p>
          </li>
        ))}
      </ol>
    </div>
  );
}

function Header({ lang, onToggleLang, menuOpen, setMenuOpen, stuck, firstNavRef, activeId, t }) {
  const toggleLabel = lang === "ar" ? "Switch to English" : "التبديل إلى العربية";
  const menuLabel = menuOpen ? t("menu.close") : t("menu.open");

  useEffect(() => {
    if (!menuOpen) return undefined;
    const onKey = (event) => {
      if (event.key === "Escape") setMenuOpen(false);
    };
    const onDown = (event) => {
      if (!event.target.closest || !event.target.closest(".site-header")) setMenuOpen(false);
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onDown, { passive: true });
    const timer = window.setTimeout(() => {
      if (document.body.classList.contains("nav-open") && firstNavRef.current) firstNavRef.current.focus();
    }, 240);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onDown);
    };
  }, [menuOpen, setMenuOpen, firstNavRef]);

  return (
    <header className={`site-header${stuck ? " is-stuck" : ""}`} id="top">
      <div className="header-inner">
        <a className="brand" href="index.html">
          <img src="assets/img/asraab-mark.svg" alt="" width="38" height="38" />
          <span className="brand-text">
            <strong>Asraab</strong> <span>{t("brand.sub")}</span>
          </span>
        </a>
        <nav className="nav" id="nav" aria-label={t("nav.aria")}>
          <a href="#manifesto" ref={firstNavRef} className={activeId === "manifesto" ? "is-active" : undefined}>
            {t("nav.manifesto")}
          </a>
          <a href="#apps" className={activeId === "apps" ? "is-active" : undefined}>
            {t("nav.apps")}
          </a>
          <a href="#standards" className={activeId === "standards" ? "is-active" : undefined}>
            {t("nav.standards")}
          </a>
          <a href="#how" className={activeId === "how" ? "is-active" : undefined}>
            {t("nav.how")}
          </a>
          <a href="#about" className={activeId === "about" ? "is-active" : undefined}>
            {t("nav.about")}
          </a>
        </nav>
        <div className="header-actions">
          <button
            className="lang-btn"
            id="langToggle"
            type="button"
            aria-label={`${toggleLabel} — ${lang === "ar" ? "EN" : "ع"}`}
            aria-pressed={lang === "ar"}
            onClick={onToggleLang}
          >
            {lang === "ar" ? "EN" : "ع"}
          </button>
          <a className="btn btn-primary btn-sm header-cta" href="#apps">
            {t("nav.browse")}
          </a>
          <button
            className="menu-btn"
            id="menuBtn"
            type="button"
            aria-label={menuLabel}
            aria-expanded={menuOpen}
            aria-controls="nav"
            onClick={() => setMenuOpen((open) => !open)}
          >
            <span></span>
          </button>
        </div>
      </div>
    </header>
  );
}

export default function App() {
  const [lang, setLang] = useState(() => {
    try {
      const saved = localStorage.getItem("asraab:lang");
      if (saved === "ar" || saved === "en") return saved;
    } catch (error) {
      // Storage can be blocked; fall back to the document language.
    }
    return document.documentElement.lang === "ar" ? "ar" : "en";
  });
  const [menuOpen, setMenuOpen] = useState(false);
  const [stuck, setStuck] = useState(false);
  const [activeId, setActiveId] = useState("manifesto");
  const reduced = useReducedMotion();
  const lenisRef = useRef(null);
  const progressRef = useRef(null);
  const firstNavRef = useRef(null);
  const appsStageRef = useRef(null);
  const appsPointer = useRef({ x: 0, y: 0, on: false });
  const appsInView = useInView(appsStageRef, "80px 0px");
  const [appsFailed, setAppsFailed] = useState(false);
  const t = (key) => translate(lang, key);

  /* ---------- Language and document metadata ---------- */
  useEffect(() => {
    const root = document.documentElement;
    root.lang = lang;
    root.dir = lang === "ar" ? "rtl" : "ltr";
    try {
      localStorage.setItem("asraab:lang", lang);
    } catch (error) {
      // Storage can be blocked; the language still applies for this visit.
    }
    const title = translate(lang, "meta.home.title");
    const description = translate(lang, "meta.home.description");
    document.title = title;
    const setMeta = (selector, value) => {
      const el = document.querySelector(selector);
      if (el) el.setAttribute("content", value);
    };
    setMeta('meta[name="description"]', description);
    setMeta('meta[property="og:title"]', title);
    setMeta('meta[property="og:description"]', description);
    setMeta('meta[name="twitter:title"]', title);
    setMeta('meta[name="twitter:description"]', description);
    setMeta('meta[property="og:locale"]', lang === "ar" ? "ar_AR" : "en_US");
    document.dispatchEvent(new CustomEvent("asraab:lang", { detail: { lang } }));
  }, [lang]);

  useEffect(() => {
    document.body.classList.toggle("nav-open", menuOpen);
    return () => document.body.classList.remove("nav-open");
  }, [menuOpen]);

  /* ---------- Smooth scroll (Lenis), skipped for reduced motion ---------- */
  useEffect(() => {
    if (reduced) return undefined;
    const lenis = new Lenis({ duration: 0.85, smoothWheel: true, wheelMultiplier: 1, touchMultiplier: 1.5 });
    lenisRef.current = lenis;
    let raf = 0;
    const loop = (time) => {
      lenis.raf(time);
      raf = window.requestAnimationFrame(loop);
    };
    raf = window.requestAnimationFrame(loop);
    return () => {
      window.cancelAnimationFrame(raf);
      lenis.destroy();
      lenisRef.current = null;
    };
  }, [reduced]);

  /* ---------- In-page anchors ---------- */
  useEffect(() => {
    const onClick = (event) => {
      const link = event.target.closest ? event.target.closest('a[href^="#"]') : null;
      if (!link || link.classList.contains("skip-link")) return;
      const hash = link.getAttribute("href");
      if (!hash || hash === "#") return;
      let target;
      try {
        target = document.querySelector(hash);
      } catch (error) {
        return;
      }
      if (!target) return;
      event.preventDefault();
      const offset = -60;
      const lenis = lenisRef.current;
      if (lenis) {
        lenis.scrollTo(target, { offset, duration: 1.15 });
      } else {
        const top = target.getBoundingClientRect().top + window.scrollY + offset;
        window.scrollTo({ top, behavior: reduced ? "auto" : "smooth" });
      }
      if (window.history && history.pushState) history.pushState(null, "", hash);
      setMenuOpen(false);
    };
    document.addEventListener("click", onClick);
    return () => document.removeEventListener("click", onClick);
  }, [reduced]);

  /* A #hash on first load lands before the React sections exist, so the
   * browser's own jump is lost. Land it once the layout is there. */
  useEffect(() => {
    const hash = window.location.hash;
    if (!hash || hash.length < 2) return undefined;
    let target;
    try {
      target = document.querySelector(hash);
    } catch (error) {
      return undefined;
    }
    if (!target) return undefined;
    const jump = () => {
      const top = target.getBoundingClientRect().top + window.scrollY - 60;
      const lenis = lenisRef.current;
      if (lenis) lenis.scrollTo(top, { immediate: true, force: true });
      else window.scrollTo(0, Math.max(0, top));
    };
    jump();
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(jump);
    return undefined;
  }, []);

  /* ---------- Scroll state: stuck header, progress bar, chapter rail ---------- */
  useEffect(() => {
    let raf = 0;
    const read = () => {
      raf = 0;
      const y = window.scrollY;
      setStuck(y > 12);
      const max = document.documentElement.scrollHeight - window.innerHeight;
      const bar = progressRef.current;
      if (bar) bar.style.transform = `scaleX(${max > 0 ? Math.min(1, Math.max(0, y / max)).toFixed(4) : 0})`;

      const line = window.innerHeight * 0.42;
      let next = "manifesto";
      for (const id of SECTION_IDS) {
        const el = document.getElementById(id);
        if (!el) continue;
        const rect = el.getBoundingClientRect();
        if (rect.top <= line) next = id;
        if (rect.top <= line && rect.bottom > line) {
          next = id;
          break;
        }
      }
      setActiveId((prev) => (prev === next ? prev : next));
    };
    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(read);
    };
    read();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    // The document grows when the GLB and fonts settle; re-measure then.
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(onScroll);
    const settle = window.setTimeout(onScroll, 1400);
    return () => {
      window.cancelAnimationFrame(raf);
      window.clearTimeout(settle);
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  }, [lang]);

  /* ---------- Reveal on scroll (one observer for the page) ---------- */
  useEffect(() => {
    const nodes = Array.from(document.querySelectorAll("[data-reveal]"));
    if (reduced || typeof IntersectionObserver === "undefined") {
      nodes.forEach((node) => node.classList.add("is-in"));
      return undefined;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) return;
          entry.target.classList.add("is-in");
          observer.unobserve(entry.target);
        });
      },
      { threshold: 0.12, rootMargin: "0px 0px -6% 0px" }
    );
    nodes.forEach((node) => {
      if (node.getBoundingClientRect().top < window.innerHeight * 0.92) node.classList.add("is-in");
      else observer.observe(node);
    });
    return () => observer.disconnect();
  }, [reduced]);

  const seek = useCallback(
    (top) => {
      const lenis = lenisRef.current;
      if (lenis) lenis.scrollTo(top, { duration: 0.7 });
      else window.scrollTo({ top, behavior: reduced ? "auto" : "smooth" });
    },
    [reduced]
  );

  const toggleLang = () => setLang((current) => (current === "ar" ? "en" : "ar"));

  const value = useMemo(() => ({ lang, t: (key) => translate(lang, key) }), [lang]);

  return (
    <LangContext.Provider value={value}>
      <div className="home-grain" aria-hidden="true" />
      <a className="skip-link" href="#main">
        {t("a11y.skip")}
      </a>
      <Header
        lang={lang}
        t={t}
        onToggleLang={toggleLang}
        menuOpen={menuOpen}
        setMenuOpen={setMenuOpen}
        stuck={stuck}
        firstNavRef={firstNavRef}
        activeId={activeId}
      />

      <main id="main" tabIndex={-1} inert={menuOpen || undefined}>
        <Hero reduced={reduced} />

        {/* ================= 01 · MANIFESTO ================= */}
        <Manifesto reduced={reduced} onSeek={seek} />

        {/* ================= 02 · APPS ================= */}
        <section
          className="chapter apps"
          id="apps"
          onPointerMove={(event) => {
            const rect = appsStageRef.current ? appsStageRef.current.getBoundingClientRect() : null;
            if (!rect || !rect.width || !rect.height) return;
            appsPointer.current.x = Math.max(-1, Math.min(1, ((event.clientX - rect.left) / rect.width - 0.5) * 2));
            appsPointer.current.y = Math.max(-1, Math.min(1, ((event.clientY - rect.top) / rect.height - 0.5) * 2));
            appsPointer.current.on = event.pointerType === "mouse";
          }}
          onPointerLeave={() => {
            appsPointer.current.on = false;
          }}
        >
          <div className="chapter-inner">
            <header className="chapter-head apps-head">
              <div>
                <span className="kicker" data-reveal>
                  {t("apps.kicker")}
                </span>
                <h2 className="h2" data-reveal>
                  {t("apps.title")}
                </h2>
              </div>
              <div className={`apps-stage${appsFailed ? " is-fallback" : ""}`} aria-hidden="true" ref={appsStageRef}>
                <ErrorBoundary fallback={null} onError={() => setAppsFailed(true)}>
                  <CratesScene pointer={appsPointer} reduced={reduced} active={appsInView} />
                </ErrorBoundary>
              </div>
            </header>

            <ul className="app-index">
              <li className="app-row" style={{ "--accent": "#ffb454" }} data-reveal>
                <a href="apps/majra/">
                  <span className="app-row__num">01</span>
                  <span className="app-row__name">Majra</span>
                  <span className="app-row__desc">{t("app.majra.tagline")}</span>
                  <span className="app-row__meta">v2.0.4 · 2.9 MB · MIT</span>
                  <span className="app-row__arrow" aria-hidden="true">
                    <ArrowUpRight strokeWidth={1.5} />
                  </span>
                  <span className="app-row__shot" aria-hidden="true">
                    <img
                      src="assets/img/majra/workbench-active-204.png"
                      alt=""
                      loading="lazy"
                      width="720"
                      height="450"
                    />
                  </span>
                </a>
              </li>
              <li className="app-row" style={{ "--accent": "#4bd6b0" }} data-reveal>
                <a href="apps/droidcrate/">
                  <span className="app-row__num">02</span>
                  <span className="app-row__name">DroidCrate</span>
                  <span className="app-row__desc">{t("app.droidcrate.tagline")}</span>
                  <span className="app-row__meta">v0.2.2 · 118.0 MB · MIT</span>
                  <span className="app-row__arrow" aria-hidden="true">
                    <ArrowUpRight strokeWidth={1.5} />
                  </span>
                  <span className="app-row__shot" aria-hidden="true">
                    <img
                      src="assets/img/droidcrate/workbench-overview-en.png"
                      alt=""
                      loading="lazy"
                      width="720"
                      height="450"
                    />
                  </span>
                </a>
              </li>
            </ul>

            <p className="apps-note" data-reveal>
              {t("home.appsNote")}
            </p>
          </div>
        </section>

        {/* ================= 03 · STANDARDS — the receipt ================= */}
        <section className="chapter standards" id="standards">
          <div className="chapter-inner">
            <div className="standards-top">
              <span className="kicker" data-reveal>
                {t("standards.kicker")}
              </span>
              <p className="standards-note" data-reveal>
                {t("standards.note")}
              </p>
            </div>

            <div className="standards-grid">
              <div className="standards-left">
                <div className="standards-big" data-reveal>
                  <span className="standards-big__num" aria-hidden="true">
                    03
                  </span>
                  <p className="standards-big__tag">
                    <b>{t("standards.sub")}</b>
                    <span>{t("standards.meta")}</span>
                  </p>
                </div>
                <span className="standards-rule" aria-hidden="true" />
                <h2 className="h2 standards-title" data-reveal>
                  {t("standards.title")}
                </h2>
                <p className="section-lede" data-reveal>
                  {t("standards.lede")}
                </p>
              </div>

              <ol className="receipt" aria-label={t("numbers.aria")} data-reveal>
                {[1, 2, 3, 4].map((n, i) => (
                  <li className={`receipt-row${i === 3 ? " receipt-row--one" : ""}`} key={n}>
                    <span className="receipt-row__num" aria-hidden="true">
                      {t(`standards.r${n}n`)}
                    </span>
                    <div className="receipt-row__body">
                      <h3>
                        <span className="visually-hidden">{t(`standards.r${n}n`)} </span>
                        {t(`standards.r${n}t`)}
                      </h3>
                      <p>{t(`standards.r${n}b`)}</p>
                    </div>
                  </li>
                ))}
              </ol>
            </div>

            <div className="standards-foot" data-reveal>
              <p>
                <b>{t("standards.footL")}</b>
              </p>
              <p>{t("standards.footR")}</p>
            </div>
          </div>
        </section>

        <div className="band" aria-hidden="true">
          <div className="band__track">
            <span>Quiet software</span>
            <i>—</i>
            <span>Loud craft</span>
            <i>—</i>
            <span>Free forever</span>
            <i>—</i>
            <span>Quiet software</span>
            <i>—</i>
            <span>Loud craft</span>
            <i>—</i>
            <span>Free forever</span>
            <i>—</i>
          </div>
        </div>

        {/* ================= 04 · HOW ================= */}
        <section className="chapter how" id="how">
          <HowSteps />
        </section>

        {/* ================= 05 · ABOUT ================= */}
        <section className="chapter about" id="about">
          <div className="chapter-inner split">
            <div>
              <span className="kicker" data-reveal>
                {t("about.kicker")}
              </span>
              <h2 className="h2" data-reveal>
                {t("about.title")}
              </h2>
              <p className="section-lede" data-reveal>
                {t("about.body")}
              </p>
              <div className="btn-row" style={{ marginTop: "1.6rem" }} data-reveal>
                <a className="btn btn-ghost btn-repo" href={REPO_MAJRA} target="_blank" rel="noopener">
                  <GithubMark />
                  {t("about.repo")}
                </a>
                <a className="btn btn-ghost btn-repo" href={REPO_DROID} target="_blank" rel="noopener">
                  <GithubMark />
                  {t("about.repo2")}
                </a>
              </div>
            </div>
            <dl className="facts" data-reveal>
              <div className="fact">
                <dt>{t("about.stat1t")}</dt>
                <dd>
                  2<small>{t("about.stat1s")}</small>
                </dd>
              </div>
              <div className="fact">
                <dt>{t("about.stat2t")}</dt>
                <dd>
                  0<small>{t("about.stat2s")}</small>
                </dd>
              </div>
              <div className="fact">
                <dt>{t("about.stat3t")}</dt>
                <dd>
                  100%<small>{t("about.stat3s")}</small>
                </dd>
              </div>
              <div className="fact">
                <dt>{t("about.stat4t")}</dt>
                <dd>
                  MIT<small>{t("about.stat4s")}</small>
                </dd>
              </div>
            </dl>
          </div>
        </section>

        {/* ================= 06 · INSTALL ================= */}
        <section className="chapter cta" id="download">
          <CtaStage reduced={reduced} />
          <div className="chapter-inner">
            <span className="kicker" data-reveal>
              {t("home.ctaKicker")}
            </span>
            <a className="cta-title" href={MAJRA_SETUP} data-reveal>
              <span>{t("cta.title")}</span>
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.2" aria-hidden="true">
                <path d="M7 17 17 7M9 7h8v8" strokeLinecap="round" strokeLinejoin="round" />
              </svg>
            </a>
            <div className="cta-foot" data-reveal>
              <p>{t("cta.body")}</p>
              <div className="btn-row">
                <a className="btn btn-primary" href={MAJRA_SETUP}>
                  <DownloadIcon />
                  <span>{t("cta.primary")}</span>
                </a>
                <a className="btn btn-ghost" href="apps/droidcrate/">
                  {t("cta.secondary")}
                </a>
              </div>
            </div>
            <p className="cta-note" data-reveal>
              {t("home.ctaNote")}
            </p>
          </div>
        </section>
      </main>

      <footer className="site-footer" inert={menuOpen || undefined}>
        <div className="wrap">
          <div className="footer-grid">
            <div className="footer-brand">
              <a className="brand" href="index.html">
                <img src="assets/img/asraab-mark.svg" alt="" width="38" height="38" />
                <span className="brand-text">
                  <strong>Asraab</strong> <span>{t("brand.sub")}</span>
                </span>
              </a>
              <p>{t("footer.tagline")}</p>
            </div>
            <div className="footer-col">
              <h3>{t("footer.appsTitle")}</h3>
              <ul>
                <li>
                  <a href="apps/majra/">Majra</a>
                </li>
                <li>
                  <a href="apps/droidcrate/">DroidCrate</a>
                </li>
                <li>
                  <a href="extension/privacy/">{t("footer.privacy")}</a>
                </li>
              </ul>
            </div>
            <div className="footer-col">
              <h3>{t("footer.projectTitle")}</h3>
              <ul>
                <li>
                  <a href={REPO_MAJRA} target="_blank" rel="noopener">
                    {t("footer.repoMajra")}
                  </a>
                </li>
                <li>
                  <a href={REPO_DROID} target="_blank" rel="noopener">
                    {t("footer.repoDroid")}
                  </a>
                </li>
                <li>
                  <a href="https://github.com/bouadjadjatamer2-hub/Majra/releases" target="_blank" rel="noopener">
                    {t("footer.releases")}
                  </a>
                </li>
              </ul>
            </div>
            <div className="footer-col">
              <h3>{t("footer.stackTitle")}</h3>
              <ul>
                <li>
                  <span>{t("footer.stack1")}</span>
                </li>
                <li>
                  <span>{t("footer.stack2")}</span>
                </li>
                <li>
                  <span>{t("footer.stack3")}</span>
                </li>
              </ul>
            </div>
          </div>
          <div className="footer-base">
            <span>
              © <span id="year">2026</span> Asraab
            </span>
            <span>{t("footer.note")}</span>
          </div>
        </div>
      </footer>

      <div className="scroll-progress" aria-hidden="true">
        <span ref={progressRef} />
      </div>

      <nav className={`chapters${reduced ? " chapters--still" : ""}`} aria-label={t("nav.sections")}>
        {RAIL.map(({ id, key }) => {
          const label = t(key);
          const active = activeId === id;
          return (
            <a
              key={id}
              href={`#${id}`}
              className={`chapters__link${active ? " is-active" : ""}`}
              aria-label={label}
              aria-current={active ? "true" : undefined}
            >
              <span className="chapters__label">{label}</span>
              <span className="chapters__dot" />
            </a>
          );
        })}
      </nav>
    </LangContext.Provider>
  );
}
