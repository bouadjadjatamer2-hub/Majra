/* Home choreography.
 *
 * The hero unmasks itself line by line over the 3D pin field, the manifesto
 * lights word by word as it reaches the middle of the screen, and the app rows
 * and ledger rise in once. Everything is additive: if GSAP or ScrollTrigger is
 * missing the page simply shows its final state.
 */
(function () {
  "use strict";
  const doc = document;
  const gsap = window.gsap;
  const ScrollTrigger = window.ScrollTrigger;
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const manifesto = doc.querySelector(".manifesto-text");

  /* ---------- Manifesto: one span per word ---------- */
  function paintWords() {
    if (!manifesto) return;
    const text = (manifesto.textContent || "").trim();
    if (!text) return;
    const words = text.split(/\s+/);
    manifesto.textContent = "";
    words.forEach((word, index) => {
      const span = doc.createElement("span");
      span.className = "w";
      span.textContent = word;
      manifesto.appendChild(span);
      if (index < words.length - 1) manifesto.appendChild(doc.createTextNode(" "));
    });
  }

  function litCount(progress) {
    if (!manifesto) return 0;
    const words = manifesto.querySelectorAll(".w");
    return Math.round(progress * words.length);
  }

  function syncWords(progress) {
    if (!manifesto) return;
    const words = manifesto.querySelectorAll(".w");
    const lit = litCount(progress);
    words.forEach((word, index) => {
      word.classList.toggle("is-lit", index < lit);
    });
  }

  paintWords();

  if (reduced || !gsap) {
    syncWords(1);
    doc.addEventListener("asraab:lang", () => {
      paintWords();
      syncWords(1);
    });
    return;
  }

  gsap.registerPlugin(ScrollTrigger);

  /* ---------- Hero entrance ---------- */
  const intro = gsap.timeline({ delay: 0.12 });
  // CSS holds the lines down with a percentage transform; GSAP reads that as
  // pixels, so normalise to yPercent before tweening it back.
  gsap.set(".hero-line__in", { yPercent: 112, y: 0 });
  intro
    .to(".hero-line__in", {
      yPercent: 0,
      duration: 1.15,
      ease: "expo.out",
      stagger: 0.11,
    })
    .from(
      ".hero-top, .hero-key, .hero-foot",
      { y: 16, autoAlpha: 0, duration: 0.9, ease: "power3.out", stagger: 0.1 },
      "-=0.72"
    );

  /* ---------- Section motion ---------- */
  gsap.to(".hero-inner", {
    yPercent: -4,
    opacity: 0.6,
    ease: "none",
    scrollTrigger: { trigger: ".hero", start: "top top", end: "bottom top", scrub: true },
  });

  ScrollTrigger.create({
    trigger: manifesto,
    start: "top 82%",
    end: "bottom 58%",
    scrub: true,
    onUpdate: (self) => syncWords(self.progress),
  });

  gsap.utils.toArray(".app-row").forEach((row) => {
    gsap.from(row, {
      y: 48,
      autoAlpha: 0,
      duration: 0.9,
      ease: "power3.out",
      scrollTrigger: { trigger: row, start: "top 90%", once: true },
    });
  });

  gsap.utils.toArray(".ledger-row").forEach((row, index) => {
    gsap.from(row, {
      y: 26,
      autoAlpha: 0,
      duration: 0.7,
      delay: (index % 4) * 0.05,
      ease: "power2.out",
      scrollTrigger: { trigger: row, start: "top 92%", once: true },
    });
  });

  gsap.from(".cta-title", {
    y: 40,
    autoAlpha: 0,
    duration: 1,
    ease: "power3.out",
    scrollTrigger: { trigger: ".cta", start: "top 72%", once: true },
  });

  /* ---------- How: the counter follows the active step ---------- */
  const stepEls = Array.from(doc.querySelectorAll(".step"));
  const counter = doc.getElementById("howNum");
  let currentStep = 0;
  if (stepEls.length) {
    stepEls[0].classList.add("is-active");
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) return;
          const index = stepEls.indexOf(entry.target);
          if (index < 0 || index === currentStep) return;
          currentStep = index;
          stepEls.forEach((step, i) => step.classList.toggle("is-active", i === index));
          if (counter) {
            counter.textContent = String(index + 1).padStart(2, "0");
            gsap.fromTo(counter, { yPercent: 40, opacity: 0 }, { yPercent: 0, opacity: 1, duration: 0.4 });
          }
        });
      },
      { rootMargin: "-46% 0px -46% 0px" }
    );
    stepEls.forEach((step) => observer.observe(step));
  }

  /* ---------- Keep the split copy alive across language switches ---------- */
  doc.addEventListener("asraab:lang", () => {
    paintWords();
    syncWords(0);
    ScrollTrigger.refresh();
  });

  if (doc.fonts && doc.fonts.ready) doc.fonts.ready.then(() => ScrollTrigger.refresh());
})();
