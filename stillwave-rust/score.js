import { detectParser, detectFormat } from "@braccato/parsers";

export function parseScore(raw, duration) {
  if (!raw?.trim() || raw.length > 512000 || /<!DOCTYPE|<!ENTITY/i.test(raw))
    throw Error("Unsupported file");
  if (raw.trimStart().startsWith("[") && /^\s*\[\s*\{/.test(raw)) {
    const payload = JSON.parse(raw);
    if (!payload.length || payload.length > 3000)
      throw Error("Invalid rich sync data");
    const lines = payload.map((l) => {
      if (
        !Number.isFinite(l.ts) ||
        !Number.isFinite(l.te) ||
        !Array.isArray(l.l) ||
        l.te < l.ts
      )
        throw Error("Invalid line");
      const words = l.l
        .map(({ c, o }, i) => {
          if (!Number.isFinite(o) || typeof c !== "string")
            throw Error("Invalid part");
          return {
            text: c.trim(),
            at: l.ts + o,
            end: l.l[i + 1] ? l.ts + l.l[i + 1].o : l.te,
          };
        })
        .filter((x) => x.text);
      return {
        at: l.ts,
        end: l.te,
        text: words.map((x) => x.text).join(" "),
        words,
      };
    });
    return { lines, plain: false };
  }
  const notes = new Map();
  if (detectFormat(raw) === "ttml" && typeof DOMParser !== "undefined") {
    const xml = new DOMParser().parseFromString(raw, "application/xml");
    if (xml.querySelector("parsererror")) throw Error("Invalid TTML");
    for (const [i, p] of Array.from(
      xml.getElementsByTagNameNS("*", "p"),
    ).entries()) {
      const key =
        p.getAttribute("itunes:key") || p.getAttribute("xml:id") || String(i);
      const extra = {};
      for (const span of Array.from(p.getElementsByTagNameNS("*", "span"))) {
        const role = span.getAttribute("ttm:role");
        if (
          role === "x-translation" ||
          role === "x-roman" ||
          role === "x-romanization"
        ) {
          extra[role === "x-translation" ? "translation" : "roman"] ??=
            span.textContent.trim();
          span.remove();
        }
      }
      notes.set(key, extra);
    }
    raw = new XMLSerializer().serializeToString(xml);
  }
  const plain = detectFormat(raw) === "plain";
  const rows = detectParser(raw).parse(raw, duration * 1000);
  if (!rows.length || rows.length > 3000) throw Error("Empty lyrics");
  const lines = rows
    .map((row, i) => {
      let parts = row.parts || [],
        words = [],
        gap = true;
      for (const p of parts) {
        const text = p.words.trim();
        if (!text) {
          gap = true;
          continue;
        }
        if (p.startTimeMs < row.startTimeMs - 150 && !p.durationMs) continue;
        const at = p.startTimeMs / 1000,
          end = at + p.durationMs / 1000;
        const last = words.at(-1);
        if (
          !gap &&
          last &&
          !/^\s/.test(p.words) &&
          last.bg === !!p.isBackground &&
          !/[\u3040-\u9fff]/u.test(text) &&
          at - last.end < 0.35
        ) {
          last.text += text;
          last.end = end;
          last.segments.push({ text, at, end });
        } else
          words.push({
            text,
            at,
            end,
            bg: !!p.isBackground,
            segments: [{ text, at, end }],
          });
        gap = /\s$/.test(p.words);
      }
      return {
        at: row.startTimeMs / 1000,
        end: (row.startTimeMs + row.durationMs) / 1000,
        text: row.isInstrumental ? "" : row.words,
        words,
        agent: row.agent,
        translation:
          row.translation?.text || Object.values(row.translations || {})[0],
        roman: row.romanization,
        ...notes.get(row.key || String(i)),
      };
    })
    .sort((a, b) => a.at - b.at);
  return { lines, plain };
}
export function progress(w, now) {
  const pieces = w.segments;
  if (!pieces || pieces.length < 2)
    return Math.min(
      1,
      Math.max(0, (now - w.at) / Math.max(0.035, w.end - w.at)),
    );
  let n = 0;
  for (const part of pieces) n += part.text.length * progress(part, now);
  return n / w.text.length;
}
