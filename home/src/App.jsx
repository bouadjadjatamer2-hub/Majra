import { useEffect, useMemo, useRef, useState } from "react";
import Lenis from "lenis";
import { LangContext, translate, useT } from "./lang.js";
import { useReducedMotion } from "./hooks.js";
import Hero from "./Hero.jsx";
import { CtaStage, ManifestoStage } from "./scenes/Decor.jsx";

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

/* Witness word by word as the manifesto crosses the reading line. */
function Manifesto({ reduced }) {
  const t = useT();
  const text = t("home.manifesto");
  const words = useMemo(() => text.split(/\s+/).filter(Boolean), [text]);
  const ref = useRef(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const spans = Array.from(el.querySelectorAll(".w"));
    if (reduced) {
      spans.forEach((span) => span.classList.add("is-lit"));
      return;
    }
    let raf = 0;
    const paint = () => {
      raf = 0;
      const rect = el.getBoundingClientRect();
      const vh = window.innerHeight;
      // Starts lighting when the copy reaches ~82% of the viewport and finishes near ~58%.
      const span = rect.height + vh * 0.28;
      const progress = Math.min(1, Math.max(0, (vh * 0.84 - rect.top) / span));
      const lit = Math.round(progress * spans.length);
      spans.forEach((spanEl, index) => spanEl.classList.toggle("is-lit", index < lit));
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
  }, [words, reduced]);

  return (
    <p className="manifesto-text" ref={ref}>
      {words.map((word, index) => (
        <span key={index}>
          {index > 0 ? " " : null}
          <span className="w">{word}</span>
        </span>
      ))}
    </p>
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
    <div className="chapter-inner how-grid">
      <div className="how-aside">
        <span className="kicker" data-reveal>
          {t("how.kicker")}
        </span>
        <h2 className="h2" data-reveal>
          {t("how.title")}
        </h2>
        <p className="how-count" aria-hidden="true">
          <span className="how-count__num">{String(active + 1).padStart(2, "0")}</span>
          <span className="how-count__total">/ 03</span>
        </p>
      </div>
      <ol className="steps" ref={listRef}>
        {steps.map(([title, body], index) => (
          <li key={title} className={`step${active === index ? " is-active" : ""}`}>
            <h3>{t(title)}</h3>
            <p>{t(body)}</p>
          </li>
        ))}
      </ol>
    </div>
  );
}

function Header({ lang, onToggleLang, menuOpen, setMenuOpen, stuck, firstNavRef, t }) {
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
        <a className="brand" href="index.html" aria-label={t("brand.aria")}>
          <img src="assets/img/asraab-mark.svg" alt="" width="38" height="38" />
          <span className="brand-text">
            <strong>Asraab</strong> <span>{t("brand.sub")}</span>
          </span>
        </a>
        <nav className="nav" id="nav" aria-label={t("nav.aria")}>
          <a href="#apps" ref={firstNavRef}>
            {t("nav.apps")}
          </a>
          <a href="#standards">{t("nav.standards")}</a>
          <a href="#how">{t("nav.how")}</a>
          <a href="#about">{t("nav.about")}</a>
        </nav>
        <div className="header-actions">
          <button
            className="lang-btn"
            id="langToggle"
            type="button"
            aria-label={toggleLabel}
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
    const lenis = new Lenis({ duration: 1.05, smoothWheel: true, wheelMultiplier: 1, touchMultiplier: 1.5 });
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
      const offset = -68;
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
      />

      <main id="main" tabIndex={-1} inert={menuOpen || undefined}>
        <Hero reduced={reduced} />

        {/* ================= 01 · MANIFESTO ================= */}
        <section className="chapter manifesto" id="manifesto">
          <div className="chapter-inner">
            <header className="chapter-head">
              <span className="kicker" data-reveal>
                {t("home.manifestoKicker")}
              </span>
            </header>
            <Manifesto reduced={reduced} />
            <span className="manifesto-mark" aria-hidden="true">
              <ManifestoStage reduced={reduced} />
            </span>
          </div>
        </section>

        {/* ================= 02 · APPS ================= */}
        <section className="chapter apps" id="apps">
          <div className="chapter-inner">
            <header className="chapter-head">
              <span className="kicker" data-reveal>
                {t("apps.kicker")}
              </span>
              <h2 className="h2" data-reveal>
                {t("apps.title")}
              </h2>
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

        {/* ================= 03 · STANDARDS ================= */}
        <section className="chapter standards" id="standards">
          <div className="chapter-inner">
            <header className="chapter-head">
              <span className="kicker" data-reveal>
                {t("standards.kicker")}
              </span>
              <h2 className="h2" data-reveal>
                {t("standards.title")}
              </h2>
              <p className="section-lede" data-reveal>
                {t("standards.lede")}
              </p>
            </header>

            <ol className="ledger">
              {[
                ["standards.s1t", "standards.s1b"],
                ["standards.s2t", "standards.s2b"],
                ["standards.s3t", "standards.s3b"],
                ["standards.s4t", "standards.s4b"],
              ].map(([title, body], index) => (
                <li className="ledger-row" key={title} data-reveal>
                  <span className="ledger-row__num">{String(index + 1).padStart(2, "0")}</span>
                  <h3 className="ledger-row__title">{t(title)}</h3>
                  <p className="ledger-row__body">{t(body)}</p>
                </li>
              ))}
            </ol>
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
                <a className="btn btn-ghost" href={REPO_MAJRA} target="_blank" rel="noopener">
                  {t("about.repo")}
                </a>
                <a className="btn btn-ghost" href={REPO_DROID} target="_blank" rel="noopener">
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
              <a className="brand" href="index.html" aria-label={t("brand.aria")}>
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
