import { useEffect, useRef, useState } from "react";

export const clamp01 = (value) => Math.min(1, Math.max(0, value));

export function useReducedMotion() {
  const [reduced, setReduced] = useState(
    () => typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
  useEffect(() => {
    const query = window.matchMedia("(prefers-reduced-motion: reduce)");
    const onChange = () => setReduced(query.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);
  return reduced;
}

/* One passive scroll listener per stage. Returns a ref whose .current is:
 *   hero  -> scrolled fraction of the hero section (0..1)
 *   other -> 0 when the section enters from below, 1 when it leaves the top */
export function useSectionProgress(ref, { hero = false } = {}) {
  const progress = useRef(0);
  useEffect(() => {
    let raf = 0;
    const read = () => {
      raf = 0;
      const el = ref.current;
      if (!el) return;
      if (hero) {
        progress.current = clamp01(window.scrollY / Math.max(1, el.offsetHeight));
      } else {
        const rect = el.getBoundingClientRect();
        progress.current = clamp01((window.innerHeight - rect.top) / (window.innerHeight + rect.height));
      }
    };
    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(read);
    };
    read();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  }, [ref, hero]);
  return progress;
}

export function useInView(ref, rootMargin = "120px 0px") {
  const [inView, setInView] = useState(true);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => entries.forEach((entry) => setInView(entry.isIntersecting)),
      { rootMargin }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref, rootMargin]);
  return inView;
}
