import { createContext, useContext } from "react";
import { EN, AR, EXTRA } from "./copy.js";

export const LangContext = createContext({ lang: "en" });

/* Tiny translator: Arabic wins when present, otherwise the English copy. */
export function translate(lang, key) {
  if (lang === "ar") return EXTRA.ar[key] ?? AR[key] ?? EN[key] ?? key;
  return EXTRA.en[key] ?? EN[key] ?? key;
}

export function useT() {
  const { lang } = useContext(LangContext);
  return (key) => translate(lang, key);
}
