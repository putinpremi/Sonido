import type { LyricLine, LyricWord, TrackInfo } from "./types";

export type CodeLang = "python" | "typescript" | "rust";

export type CodeTokenKind =
  | "kw"
  | "fn"
  | "var"
  | "type"
  | "str"
  | "punct"
  | "comment"
  | "errorTarget";

export interface CodeToken {
  text: string;
  kind: CodeTokenKind;
  startMs: number;
  endMs: number;
  charStart: number;
  charEnd: number;
}

export interface CodeLine {
  lineNo: number;
  indent: number;
  tokens: CodeToken[];
  totalChars: number;
  startMs: number;
  endMs: number;
  diagnostic: string | null;
  isComment: boolean;
  isSectionStart: boolean;
}

export interface CodeIdeDocument {
  fileName: string;
  lang: CodeLang;
  lines: CodeLine[];
  darkFlipLineIdx: number;
}

type DraftToken = Omit<CodeToken, "charStart" | "charEnd">;

function toIdent(raw: string, camel = false): string {
  const cleaned = raw
    .toLowerCase()
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  const safe = cleaned || "echo";
  if (!camel) return safe;
  return safe.replace(/_([a-z0-9])/g, (_, ch: string) => ch.toUpperCase());
}

function stripPunct(raw: string): string {
  return raw.replace(/[,!?;:."“”]+$/g, "").trim();
}

function cleanLower(raw: string): string {
  return stripPunct(raw).toLowerCase();
}

function splitWordsOrSynth(line: LyricLine): LyricWord[] {
  if (line.words.length > 0) {
    return line.words;
  }
  const parts = line.text.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return [];
  const totalDur = Math.max(300, line.endMs - line.startMs);
  const totalChars = Math.max(1, parts.reduce((acc, w) => acc + w.length, 0));
  let cur = line.startMs;
  return parts.map((text, idx) => {
    const slice = Math.round((totalDur * text.length) / totalChars);
    const end = idx === parts.length - 1 ? Math.max(cur + 60, line.endMs) : cur + Math.max(60, slice);
    const word: LyricWord = { text, startMs: cur, endMs: end };
    cur = end;
    return word;
  });
}

function detectDiagnostic(text: string, idx: number, lang: CodeLang): string | null {
  const lower = text.toLowerCase();
  if (/(don't|dont|not)\s+(need|want|care|know)/.test(lower)) {
    return lang === "rust"
      ? "panic!(\"assertion failed: false\")"
      : lang === "typescript"
        ? "AssertionError: false"
        : "AssertionError: False";
  }
  if (/\b(miss you|miss u|missin|missing|alone|empty)\b/.test(lower)) {
    return lang === "rust"
      ? "Err(NotFound(\"you\"))"
      : "ReferenceError: you is undefined";
  }
  if (/\b(broken|hurt|bleach|cry|pain|fade|lying|lie|apart)\b/.test(lower)) {
    return lang === "rust"
      ? "warning: heart_overflow"
      : "RuntimeWarning: heart_overflow";
  }
  if (/\b(hard to|can't|cant|never|stop|leave|lost)\b/.test(lower) && idx % 2 === 1) {
    return lang === "typescript"
      ? "TypeError: invalid state"
      : "ValueError: state_mismatch";
  }
  return null;
}

function isAdlibComment(text: string, words: LyricWord[], gapBefore: number): boolean {
  const cleaned = text.toLowerCase().replace(/[^a-z0-9\s]/g, "").trim();
  if (!cleaned) return true;
  if (/^(and\s+)?(oh+|ooh+|ah+|uh+|hmm+|yeah+|yea+|no+|la+|na+|mmm+|hey+|woah+|whoa+)(\s+(oh+|no+|yeah+|ooh+|ah+))*$/.test(cleaned)) {
    return true;
  }
  return words.length <= 2 && cleaned.length <= 10 && gapBefore > 1300;
}

function finalizeTokens(rawTokens: DraftToken[]): {
  tokens: CodeToken[];
  totalChars: number;
} {
  let offset = 0;
  const tokens: CodeToken[] = [];
  for (const t of rawTokens) {
    if (!t.text) continue;
    tokens.push({
      ...t,
      endMs: Math.max(t.startMs + 40, t.endMs),
      charStart: offset,
      charEnd: offset + t.text.length,
    });
    offset += t.text.length;
  }
  return { tokens, totalChars: offset };
}

function pushWords(
  out: DraftToken[],
  words: LyricWord[],
  kind: CodeTokenKind,
  joiner: string,
  transform?: (raw: string) => string,
) {
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const base = transform ? transform(w.text) : w.text.trim();
    if (!base) continue;
    const suffix = i < words.length - 1 ? joiner : "";
    out.push({
      text: base + suffix,
      kind,
      startMs: w.startMs,
      endMs: w.endMs,
    });
  }
}

function pushQuotedWords(
  out: DraftToken[],
  words: LyricWord[],
  quoteChar: '"' | "`" = '"',
  highlightVar = false,
) {
  if (words.length === 0) return;
  out.push({
    text: quoteChar,
    kind: "str",
    startMs: words[0].startMs,
    endMs: words[0].startMs,
  });
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const clean = stripPunct(w.text);
    if (!clean) continue;
    const lower = clean.toLowerCase();
    const trail = i < words.length - 1 ? " " : "";
    if (highlightVar && (lower === "you" || lower === "me") && i > 0) {
      out.push({ text: "{", kind: "punct", startMs: w.startMs, endMs: w.startMs });
      out.push({ text: lower, kind: "var", startMs: w.startMs, endMs: w.endMs });
      out.push({ text: "}" + trail, kind: "punct", startMs: w.endMs, endMs: w.endMs });
    } else {
      out.push({
        text: clean + trail,
        kind: "str",
        startMs: w.startMs,
        endMs: w.endMs,
      });
    }
  }
  const lastEnd = words[words.length - 1].endMs;
  out.push({ text: quoteChar, kind: "str", startMs: lastEnd, endMs: lastEnd });
}

function pushStringArray(out: DraftToken[], words: LyricWord[]) {
  if (words.length === 0) return;
  out.push({ text: "[", kind: "punct", startMs: words[0].startMs, endMs: words[0].startMs });
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const clean = stripPunct(w.text) || w.text.trim();
    const comma = i < words.length - 1 ? ", " : "";
    out.push({
      text: `"${clean}"`,
      kind: "str",
      startMs: w.startMs,
      endMs: w.endMs,
    });
    if (comma) {
      out.push({ text: comma, kind: "punct", startMs: w.endMs, endMs: w.endMs });
    }
  }
  const endAt = words[words.length - 1].endMs;
  out.push({ text: "]", kind: "punct", startMs: endAt, endMs: endAt });
}

export function buildCodeIdeDocument(
  track: TrackInfo | null,
  lyricsLines: LyricLine[],
  lang: CodeLang = "python",
): CodeIdeDocument {
  const rawTitle = (track?.title || "sonido_track").trim();
  const slug = rawTitle
    .replace(/\([^)]*\)|\[[^\]]*\]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  const fnName = slug || "listen_now";
  const camelFn = toIdent(fnName, true);
  const fileName =
    lang === "typescript" ? `${fnName}.ts` : lang === "rust" ? `${fnName}.rs` : `${fnName}.py`;

  const lines: CodeLine[] = [];

  // Line 01: header signature matching chosen language
  const headerTokens: DraftToken[] =
    lang === "typescript"
      ? [
          { text: "export async function ", kind: "kw", startMs: 0, endMs: 0 },
          { text: camelFn, kind: "fn", startMs: 0, endMs: 0 },
          { text: "(", kind: "punct", startMs: 0, endMs: 0 },
          { text: "you", kind: "var", startMs: 0, endMs: 0 },
          { text: ": ", kind: "punct", startMs: 0, endMs: 0 },
          { text: "Heart", kind: "type", startMs: 0, endMs: 0 },
          { text: ") {", kind: "punct", startMs: 0, endMs: 0 },
        ]
      : lang === "rust"
        ? [
            { text: "pub async fn ", kind: "kw", startMs: 0, endMs: 0 },
            { text: fnName, kind: "fn", startMs: 0, endMs: 0 },
            { text: "(", kind: "punct", startMs: 0, endMs: 0 },
            { text: "you", kind: "var", startMs: 0, endMs: 0 },
            { text: ": &", kind: "punct", startMs: 0, endMs: 0 },
            { text: "Heart", kind: "type", startMs: 0, endMs: 0 },
            { text: ") {", kind: "punct", startMs: 0, endMs: 0 },
          ]
        : [
            { text: "async def ", kind: "kw", startMs: 0, endMs: 0 },
            { text: fnName, kind: "fn", startMs: 0, endMs: 0 },
            { text: "(", kind: "punct", startMs: 0, endMs: 0 },
            { text: "you", kind: "var", startMs: 0, endMs: 0 },
            { text: "):", kind: "punct", startMs: 0, endMs: 0 },
          ];

  const headerFin = finalizeTokens(headerTokens);
  lines.push({
    lineNo: 1,
    indent: 0,
    tokens: headerFin.tokens,
    totalChars: headerFin.totalChars,
    startMs: 0,
    endMs: 0,
    diagnostic: null,
    isComment: false,
    isSectionStart: false,
  });

  let indentLevel = 1;
  let darkFlipLineIdx = -1;
  let lastPattern = "";
  let variantCursor = 0;

  for (let i = 0; i < lyricsLines.length; i++) {
    const src = lyricsLines[i];
    const words = splitWordsOrSynth(src);
    if (words.length === 0) continue;

    const prevEnd = i > 0 ? lyricsLines[i - 1].endMs : 0;
    const gapBefore = Math.max(0, src.startMs - prevEnd);
    const w0Lower = cleanLower(words[0].text);
    const w1Lower = words[1] ? cleanLower(words[1].text) : "";
    const fullLower = src.text.toLowerCase();
    const diag = detectDiagnostic(src.text, i, lang);
    const adlib = isAdlibComment(src.text, words, gapBefore);
    const isLast = i === lyricsLines.length - 1;
    const camel = lang === "typescript";

    const rawTokens: DraftToken[] = [];
    let nextIndent = 1;
    let isSectionStart = false;
    let patternUsed = "call";

    const pickVariety = (pool: string[]): string => {
      const filtered = pool.filter((p) => p !== lastPattern);
      const list = filtered.length > 0 ? filtered : pool;
      const chosen = list[variantCursor % list.length];
      variantCursor += 1;
      return chosen;
    };

    if (adlib) {
      if (indentLevel > 1) indentLevel = 1;
      isSectionStart = true;
      patternUsed = "comment";
      rawTokens.push({
        text: lang === "python" ? "# " : "// ",
        kind: "comment",
        startMs: Math.max(0, src.startMs - 70),
        endMs: src.startMs,
      });
      pushWords(rawTokens, words, "comment", " ");
      nextIndent = 1;
    } else if (w0Lower === "from" && words.length >= 2 && lang === "python") {
      if (indentLevel > 1) indentLevel = 1;
      patternUsed = "from_import";
      if (words.length >= 3) {
        const modEnd = words.length >= 4 ? 2 : 2;
        rawTokens.push({ text: "from ", kind: "kw", startMs: words[0].startMs, endMs: words[0].endMs });
        pushWords(rawTokens, words.slice(1, modEnd), "type", "_", (w) => toIdent(w));
        rawTokens.push({ text: " import ", kind: "kw", startMs: words[modEnd].startMs, endMs: words[modEnd].startMs });
        pushWords(rawTokens, words.slice(modEnd), "var", ", ", (w) => toIdent(w));
      } else {
        rawTokens.push({ text: "from ", kind: "kw", startMs: words[0].startMs, endMs: words[0].endMs });
        rawTokens.push({ text: toIdent(words[1].text), kind: "type", startMs: words[1].startMs, endMs: words[1].endMs });
        rawTokens.push({ text: " import ", kind: "kw", startMs: words[1].endMs, endMs: words[1].endMs });
        rawTokens.push({ text: "*", kind: "punct", startMs: words[1].endMs, endMs: words[1].endMs });
      }
      nextIndent = 1;
    } else if ((w0Lower === "if" || w0Lower === "while" || w0Lower === "when") && words.length >= 3) {
      if (indentLevel > 1) indentLevel = 1;
      patternUsed = w0Lower === "while" ? "while" : "if";
      const kw = w0Lower === "while" ? "while " : "if ";
      const tail = words.slice(1);
      const lastLower = cleanLower(tail[tail.length - 1].text);

      rawTokens.push({ text: kw, kind: "kw", startMs: words[0].startMs, endMs: words[0].endMs });
      if (lang !== "python") rawTokens.push({ text: "(", kind: "punct", startMs: tail[0].startMs, endMs: tail[0].startMs });

      if (["you", "me", "us"].includes(lastLower)) {
        pushWords(rawTokens, tail.slice(0, -1), "fn", camel ? "" : "_", (w) => toIdent(w, camel));
        rawTokens.push({ text: "(", kind: "punct", startMs: tail[tail.length - 1].startMs, endMs: tail[tail.length - 1].startMs });
        rawTokens.push({ text: lastLower, kind: "var", startMs: tail[tail.length - 1].startMs, endMs: tail[tail.length - 1].endMs });
        rawTokens.push({
          text: lang === "python" ? "):" : ")) {",
          kind: "punct",
          startMs: tail[tail.length - 1].endMs,
          endMs: tail[tail.length - 1].endMs,
        });
      } else {
        const splitAt = Math.min(2, tail.length - 1);
        pushWords(rawTokens, tail.slice(0, splitAt), "fn", camel ? "" : "_", (w) => toIdent(w, camel));
        const argWords = tail.slice(splitAt);
        rawTokens.push({ text: "(", kind: "punct", startMs: argWords[0].startMs, endMs: argWords[0].startMs });
        pushQuotedWords(rawTokens, argWords);
        const endAt = argWords[argWords.length - 1].endMs;
        rawTokens.push({
          text: lang === "python" ? "):" : ")) {",
          kind: "punct",
          startMs: endAt,
          endMs: endAt,
        });
      }
      nextIndent = 2;
    } else if (w0Lower === "for" && words.length >= 4) {
      if (indentLevel > 1) indentLevel = 1;
      patternUsed = "for_in";
      const inIdx = words.findIndex((w, wi) => wi > 1 && cleanLower(w.text) === "in");
      const mid = inIdx > 1 && inIdx < words.length - 1 ? inIdx : Math.min(4, words.length - 1);
      const iterWords = words.slice(1, mid);
      const targetWords = inIdx > 1 ? words.slice(mid + 1) : words.slice(mid);
      rawTokens.push({ text: lang === "typescript" ? "for (const " : "for ", kind: "kw", startMs: words[0].startMs, endMs: words[0].endMs });
      pushWords(rawTokens, iterWords, "var", "_", (w) => toIdent(w));
      const inTs = inIdx > 1 ? words[inIdx] : targetWords[0];
      rawTokens.push({ text: lang === "typescript" ? " of " : " in ", kind: "kw", startMs: inTs.startMs, endMs: inTs.endMs });
      pushWords(rawTokens, targetWords, "var", "_", (w) => toIdent(w));
      const endAt = targetWords[targetWords.length - 1].endMs;
      rawTokens.push({ text: lang === "python" ? ":" : lang === "typescript" ? ") {" : " {", kind: "punct", startMs: endAt, endMs: endAt });
      nextIndent = 2;
    } else if (w0Lower === "with" && words.length >= 4 && lang === "python") {
      if (indentLevel > 1) indentLevel = 1;
      patternUsed = "with";
      const splitAt = words.length >= 5 ? 4 : 3;
      const fnWords = words.slice(1, splitAt);
      const argWords = words.slice(splitAt);
      rawTokens.push({ text: "with ", kind: "kw", startMs: words[0].startMs, endMs: words[0].endMs });
      pushWords(rawTokens, fnWords, "fn", "_", (w) => toIdent(w));
      rawTokens.push({ text: "(", kind: "punct", startMs: argWords[0].startMs, endMs: argWords[0].startMs });
      pushQuotedWords(rawTokens, argWords);
      const endAt = argWords[argWords.length - 1].endMs;
      rawTokens.push({ text: "):", kind: "punct", startMs: endAt, endMs: endAt });
      nextIndent = 2;
    } else if (
      words.length >= 2 &&
      words.length <= 4 &&
      (words[0].text.toLowerCase().endsWith("'s") ||
        words[0].text.toLowerCase().endsWith("’s") ||
        w1Lower === "is" ||
        w1Lower === "was" ||
        w1Lower === "are") &&
      lastPattern !== "assign_eq"
    ) {
      patternUsed = "assign_eq";
      const lhsClean = toIdent(words[0].text.replace(/['’]s$/i, ""), camel);
      const rhsStart = w1Lower === "is" || w1Lower === "was" || w1Lower === "are" ? 2 : 1;
      const rhsWords = words.slice(rhsStart);
      if (lang === "typescript") {
        rawTokens.push({ text: "const ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
      } else if (lang === "rust") {
        rawTokens.push({ text: "let ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
      }
      rawTokens.push({ text: lhsClean, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
      rawTokens.push({ text: " = ", kind: "punct", startMs: rhsWords[0].startMs, endMs: rhsWords[0].startMs });
      pushQuotedWords(rawTokens, rhsWords);
      if (lang !== "python") {
        const endAt = rhsWords[rhsWords.length - 1].endMs;
        rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
      }
      nextIndent = indentLevel;
    } else {
      // High-variety expressive dispatcher — picks diverse structures per lyric line!
      const candidatePool: string[] = [];

      if (diag !== null && words.length >= 3) {
        candidatePool.push("raise_err");
      }
      if (["i", "you", "we", "they", "she", "he"].includes(w0Lower) && words.length >= 3) {
        candidatePool.push("method_call", "assert_expr", "await_call", "return_stmt");
      }
      if (words.length >= 4) {
        candidatePool.push("array_list", "fstring_assign", "lambda_expr", "await_call", "method_chain");
      }
      if (words.length >= 2 && words.length <= 5) {
        candidatePool.push("print_log", "decorator_or_attr", "dict_entry", "assert_expr", "yield_stmt");
      }
      if (isLast) {
        candidatePool.unshift("return_stmt");
      }
      if (candidatePool.length === 0) {
        candidatePool.push("print_log", "fn_call");
      }

      patternUsed = isLast ? "return_stmt" : pickVariety(candidatePool);

      const subj = toIdent(words[0].text, camel);
      const splitHead = words.length >= 5 ? 2 : words.length >= 3 ? 1 : 1;
      const headWords = words.slice(0, splitHead);
      const tailWords = words.slice(splitHead);
      const endAt = words[words.length - 1].endMs;

      switch (patternUsed) {
        case "raise_err": {
          const errName = lang === "rust" ? "Err" : lang === "typescript" ? "HeartError" : "HeartError";
          if (lang === "rust") {
            rawTokens.push({ text: "return ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
            rawTokens.push({ text: errName, kind: "type", startMs: words[0].startMs, endMs: words[0].startMs });
            rawTokens.push({ text: "(", kind: "punct", startMs: words[0].startMs, endMs: words[0].startMs });
            pushQuotedWords(rawTokens, words);
            rawTokens.push({ text: ");", kind: "punct", startMs: endAt, endMs: endAt });
          } else {
            rawTokens.push({
              text: lang === "typescript" ? "throw new " : "raise ",
              kind: "kw",
              startMs: words[0].startMs,
              endMs: words[0].startMs,
            });
            rawTokens.push({ text: errName, kind: "type", startMs: words[0].startMs, endMs: words[0].startMs });
            rawTokens.push({ text: "(", kind: "punct", startMs: words[0].startMs, endMs: words[0].startMs });
            pushQuotedWords(rawTokens, words);
            rawTokens.push({ text: lang === "typescript" ? ");" : ")", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "await_call": {
          if (lang === "rust") {
            pushWords(rawTokens, headWords, "fn", "_", (w) => toIdent(w));
            rawTokens.push({ text: "(", kind: "punct", startMs: tailWords[0]?.startMs ?? words[0].startMs, endMs: tailWords[0]?.startMs ?? words[0].startMs });
            pushQuotedWords(rawTokens, tailWords.length ? tailWords : words);
            rawTokens.push({ text: ").", kind: "punct", startMs: endAt, endMs: endAt });
            rawTokens.push({ text: "await", kind: "kw", startMs: endAt, endMs: endAt });
            rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
          } else {
            rawTokens.push({ text: "await ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
            pushWords(rawTokens, headWords, "fn", camel ? "" : "_", (w) => toIdent(w, camel));
            rawTokens.push({ text: "(", kind: "punct", startMs: tailWords[0]?.startMs ?? words[0].startMs, endMs: tailWords[0]?.startMs ?? words[0].startMs });
            pushQuotedWords(rawTokens, tailWords.length ? tailWords : words);
            rawTokens.push({ text: lang === "typescript" ? ");" : ")", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "assert_expr": {
          const kw = lang === "rust" ? "assert!(" : lang === "typescript" ? "expect(" : "assert ";
          rawTokens.push({ text: kw, kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
          rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
          const cmp = fullLower.includes("not") || fullLower.includes("don't") || fullLower.includes("never") ? " != " : " == ";
          rawTokens.push({ text: lang === "typescript" ? `)${cmp === " == " ? ".toBe(" : ".not.toBe("}` : cmp, kind: "punct", startMs: tailWords[0]?.startMs ?? words[0].endMs, endMs: tailWords[0]?.startMs ?? words[0].endMs });
          pushQuotedWords(rawTokens, tailWords.length ? tailWords : words);
          if (lang !== "python") {
            rawTokens.push({ text: ");", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "array_list": {
          if (lang === "typescript") {
            rawTokens.push({ text: "const ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
          } else if (lang === "rust") {
            rawTokens.push({ text: "let ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
          }
          rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
          rawTokens.push({
            text: lang === "rust" ? " = vec!" : " = ",
            kind: "punct",
            startMs: tailWords[0].startMs,
            endMs: tailWords[0].startMs,
          });
          pushStringArray(rawTokens, tailWords);
          if (lang !== "python") {
            rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "fstring_assign": {
          if (lang === "typescript") {
            rawTokens.push({ text: "const ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
          } else if (lang === "rust") {
            rawTokens.push({ text: "let ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
          }
          rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
          rawTokens.push({
            text: lang === "python" ? " = f" : lang === "rust" ? " = format!(" : " = ",
            kind: "punct",
            startMs: tailWords[0].startMs,
            endMs: tailWords[0].startMs,
          });
          pushQuotedWords(rawTokens, tailWords, lang === "typescript" ? "`" : '"', lang !== "rust");
          if (lang === "rust") {
            rawTokens.push({ text: ");", kind: "punct", startMs: endAt, endMs: endAt });
          } else if (lang === "typescript") {
            rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "lambda_expr": {
          if (lang === "python") {
            rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
            rawTokens.push({ text: " = ", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
            rawTokens.push({ text: "lambda ", kind: "kw", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
            rawTokens.push({ text: "you", kind: "var", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
            rawTokens.push({ text: ": ", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
            pushQuotedWords(rawTokens, tailWords);
          } else if (lang === "typescript") {
            rawTokens.push({ text: "const ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
            rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
            rawTokens.push({ text: " = (you) => ", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
            pushQuotedWords(rawTokens, tailWords);
            rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
          } else {
            rawTokens.push({ text: "let ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
            rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
            rawTokens.push({ text: " = |you| ", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
            pushQuotedWords(rawTokens, tailWords);
            rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "print_log": {
          const logFn = lang === "rust" ? "println!" : lang === "typescript" ? "console.log" : "print";
          rawTokens.push({ text: logFn, kind: "fn", startMs: words[0].startMs, endMs: words[0].startMs });
          rawTokens.push({ text: "(", kind: "punct", startMs: words[0].startMs, endMs: words[0].startMs });
          pushQuotedWords(rawTokens, words);
          rawTokens.push({ text: lang === "python" ? ")" : ");", kind: "punct", startMs: endAt, endMs: endAt });
          break;
        }
        case "decorator_or_attr": {
          if (lang === "python") {
            rawTokens.push({ text: "@", kind: "type", startMs: words[0].startMs, endMs: words[0].startMs });
            pushWords(rawTokens, headWords, "type", "_", (w) => toIdent(w));
            if (tailWords.length > 0) {
              rawTokens.push({ text: "(", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
              pushQuotedWords(rawTokens, tailWords);
              rawTokens.push({ text: ")", kind: "punct", startMs: endAt, endMs: endAt });
            }
          } else if (lang === "rust") {
            rawTokens.push({ text: "Some(", kind: "type", startMs: words[0].startMs, endMs: words[0].startMs });
            pushQuotedWords(rawTokens, words);
            rawTokens.push({ text: ");", kind: "punct", startMs: endAt, endMs: endAt });
          } else {
            rawTokens.push({ text: "Promise.resolve(", kind: "type", startMs: words[0].startMs, endMs: words[0].startMs });
            pushQuotedWords(rawTokens, words);
            rawTokens.push({ text: ");", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "dict_entry": {
          const key = toIdent(words[0].text, camel);
          rawTokens.push({ text: "mood = {", kind: "var", startMs: words[0].startMs, endMs: words[0].startMs });
          rawTokens.push({ text: `"${key}"`, kind: "str", startMs: words[0].startMs, endMs: words[0].endMs });
          rawTokens.push({ text: ": ", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
          pushQuotedWords(rawTokens, tailWords);
          rawTokens.push({ text: lang === "python" ? "}" : "};", kind: "punct", startMs: endAt, endMs: endAt });
          break;
        }
        case "yield_stmt": {
          rawTokens.push({
            text: lang === "rust" ? "emit!(" : "yield ",
            kind: "kw",
            startMs: words[0].startMs,
            endMs: words[0].startMs,
          });
          rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
          rawTokens.push({ text: ".", kind: "punct", startMs: tailWords[0].startMs, endMs: tailWords[0].startMs });
          pushWords(rawTokens, tailWords.slice(0, 1), "fn", "_", (w) => toIdent(w, camel));
          rawTokens.push({ text: "(", kind: "punct", startMs: tailWords[0].endMs, endMs: tailWords[0].endMs });
          if (tailWords.length > 1) {
            pushQuotedWords(rawTokens, tailWords.slice(1));
          } else {
            rawTokens.push({ text: "you", kind: "var", startMs: tailWords[0].endMs, endMs: tailWords[0].endMs });
          }
          rawTokens.push({ text: lang === "python" ? ")" : ");", kind: "punct", startMs: endAt, endMs: endAt });
          break;
        }
        case "return_stmt": {
          rawTokens.push({ text: "return ", kind: "kw", startMs: words[0].startMs, endMs: words[0].startMs });
          if (words.length >= 3) {
            rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
            rawTokens.push({ text: ".", kind: "punct", startMs: words[1].startMs, endMs: words[1].startMs });
            rawTokens.push({
              text: toIdent(words[1].text, camel),
              kind: diag ? "errorTarget" : "fn",
              startMs: words[1].startMs,
              endMs: words[1].endMs,
            });
            rawTokens.push({ text: "(", kind: "punct", startMs: words[2].startMs, endMs: words[2].startMs });
            pushQuotedWords(rawTokens, words.slice(2));
            rawTokens.push({ text: lang === "python" ? ")" : ");", kind: "punct", startMs: endAt, endMs: endAt });
          } else {
            pushQuotedWords(rawTokens, words);
            if (lang !== "python") rawTokens.push({ text: ";", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
        case "method_chain": {
          const splitMid = Math.max(2, Math.floor(words.length / 2));
          const left = words.slice(0, splitMid);
          const right = words.slice(splitMid);
          rawTokens.push({ text: subj, kind: "var", startMs: left[0].startMs, endMs: left[0].endMs });
          rawTokens.push({ text: ".", kind: "punct", startMs: left[0].endMs, endMs: left[0].endMs });
          pushWords(rawTokens, left.slice(1), "fn", "_", (w) => toIdent(w, camel));
          rawTokens.push({ text: "().", kind: "punct", startMs: right[0].startMs, endMs: right[0].startMs });
          pushWords(rawTokens, right.slice(0, 1), "fn", "_", (w) => toIdent(w, camel));
          rawTokens.push({ text: "(", kind: "punct", startMs: right[0].endMs, endMs: right[0].endMs });
          if (right.length > 1) {
            pushQuotedWords(rawTokens, right.slice(1));
          } else {
            rawTokens.push({ text: lang === "python" ? "True" : "true", kind: "kw", startMs: endAt, endMs: endAt });
          }
          rawTokens.push({ text: lang === "python" ? ")" : ");", kind: "punct", startMs: endAt, endMs: endAt });
          break;
        }
        case "method_call":
        default: {
          if (words.length >= 3) {
            const mLen = words.length >= 4 && ["don't", "dont", "can't", "cant", "never", "just", "still"].includes(w1Lower) ? 2 : 1;
            const mWords = words.slice(1, 1 + mLen);
            const argWords = words.slice(1 + mLen);
            rawTokens.push({ text: subj, kind: "var", startMs: words[0].startMs, endMs: words[0].endMs });
            rawTokens.push({ text: ".", kind: "punct", startMs: mWords[0].startMs, endMs: mWords[0].startMs });
            pushWords(rawTokens, mWords, diag ? "errorTarget" : "fn", camel ? "" : "_", (w) => toIdent(w, camel));
            rawTokens.push({ text: "(", kind: "punct", startMs: argWords[0].startMs, endMs: argWords[0].startMs });
            if (argWords.length === 1 && ["you", "me", "us", "it", "them"].includes(cleanLower(argWords[0].text))) {
              rawTokens.push({
                text: cleanLower(argWords[0].text),
                kind: diag ? "errorTarget" : "var",
                startMs: argWords[0].startMs,
                endMs: argWords[0].endMs,
              });
            } else {
              pushQuotedWords(rawTokens, argWords);
            }
            rawTokens.push({ text: lang === "python" ? ")" : ");", kind: "punct", startMs: endAt, endMs: endAt });
          } else {
            pushWords(rawTokens, headWords, "fn", camel ? "" : "_", (w) => toIdent(w, camel));
            rawTokens.push({ text: "(", kind: "punct", startMs: tailWords[0]?.startMs ?? words[0].startMs, endMs: tailWords[0]?.startMs ?? words[0].startMs });
            if (tailWords.length > 0) {
              pushQuotedWords(rawTokens, tailWords);
            }
            rawTokens.push({ text: lang === "python" ? ")" : ");", kind: "punct", startMs: endAt, endMs: endAt });
          }
          break;
        }
      }
      nextIndent = indentLevel;
    }

    lastPattern = patternUsed;

    const fin = finalizeTokens(rawTokens);
    const lineStart = src.startMs;
    const lineEnd = Math.max(src.endMs, words[words.length - 1].endMs);
    const lineIdx = lines.length;

    lines.push({
      lineNo: lineIdx + 1,
      indent: indentLevel,
      tokens: fin.tokens,
      totalChars: fin.totalChars,
      startMs: lineStart,
      endMs: lineEnd,
      diagnostic: adlib ? null : diag,
      isComment: adlib,
      isSectionStart,
    });

    if (darkFlipLineIdx < 0 && lineIdx >= 6 && (isSectionStart || gapBefore > 900)) {
      darkFlipLineIdx = lineIdx;
    }

    indentLevel = nextIndent;
  }

  if (darkFlipLineIdx < 0 && lines.length > 6) {
    darkFlipLineIdx = Math.min(lines.length - 1, Math.max(6, Math.floor(lines.length * 0.22)));
  }

  return { fileName, lang, lines, darkFlipLineIdx };
}

export function visibleCodeCharsAt(line: CodeLine, effPosMs: number): number {
  if (line.startMs === 0 && line.endMs === 0) return line.totalChars;
  if (effPosMs < line.startMs) return 0;
  if (effPosMs >= line.endMs) return line.totalChars;

  let count = 0;
  for (const tok of line.tokens) {
    if (effPosMs < tok.startMs) {
      break;
    }
    if (effPosMs >= tok.endMs || tok.endMs <= tok.startMs) {
      count = tok.charEnd;
      continue;
    }
    const frac = Math.min(1, Math.max(0, (effPosMs - tok.startMs) / (tok.endMs - tok.startMs)));
    const partial = Math.max(1, Math.ceil(tok.text.length * frac));
    count = tok.charStart + partial;
    break;
  }
  return Math.min(line.totalChars, count);
}
