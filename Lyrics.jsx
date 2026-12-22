import React, { useEffect, useMemo, useRef, useState } from "react";
import { Timer, LocateFixed, Minus, Plus } from "lucide-react";

function stamp(at) {
  const cs = Math.round(at * 100);
  return (
    Math.floor(cs / 6000) +
    ":" +
    String(Math.floor(cs / 100) % 60).padStart(2, "0") +
    "." +
    String(cs % 100).padStart(2, "0")
  );
}

function prepare(lines, duration) {
  return lines.map((l, i) => {
    const end = lines[i + 1]?.at ?? duration;
    let words = l.words;
    if (!words?.length) {
      let parts = l.text.trim().split(/\s+/).filter(Boolean);
      if (
        parts.length === 1 &&
        /[\u3040-\u30ff\u3400-\u9fff\u0e00-\u0e7f]/u.test(l.text) &&
        Intl.Segmenter
      ) {
        parts = Array.from(
          new Intl.Segmenter(undefined, { granularity: "word" }).segment(
            l.text,
          ),
          (s) => s.segment,
        );
      }
      const weights = parts.map((w) => Math.max(2, Math.sqrt(w.length) * 2));
      const span = Math.min(Math.max(0, end - l.at), parts.length * 0.68 + 1);
      const scale = span / (weights.reduce((a, b) => a + b, 0) || 1);
      let elapsed = 0;
      words = parts.map((text, k) => {
        const at = l.at + elapsed;
        elapsed += weights[k] * scale;
        return { text, at };
      });
    }
    return {
      ...l,
      estimated: !l.words?.length,
      words: words.map((w, k) => ({
        ...w,
        end: Math.min(
          words[k + 1]?.at ?? end,
          Math.max(w.end ?? 0, w.at + (words[k + 1]?.at ? 0.65 : 0.36)),
        ),
      })),
    };
  });
}

export default function Lyrics({ audio, lyrics, duration, seek, id }) {
  const lines = useMemo(
    () => prepare(lyrics?.lines || [], duration),
    [lyrics, duration],
  );
  const [times, showTimes] = useState(false),
    [manual, hold] = useState(false);
  const [offset, adjust] = useState(
    () => Number(localStorage.getItem("offset:" + id)) || 0,
  );
  const viewport = useRef(null);
  useEffect(() => {
    const box = viewport.current,
      player = audio.current;
    if (!player || !box || !lines.length) return;
    const rows = Array.from(box.children);
    let frame,
      last = -2,
      previous,
      painted = -2;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    function draw() {
      const now = player.currentTime + offset;
      const index = lines.findLastIndex((l) => l.at <= now);
      if (index !== last) {
        if (last >= 0) rows[last].classList.remove("current");
        const row = rows[index];
        if (row) {
          row.classList.add("current");
          if (!manual)
            box.scrollTo({
              top: row.offsetTop - (box.clientHeight - row.offsetHeight) / 2,
              behavior: reduced || last === -2 ? "instant" : "smooth",
            });
        }
        previous?.classList.remove("live");
        previous = null;
        painted = -2;
        last = index;
      }
      if (index >= 0) {
        const line = lines[index];
        const k = line.words.findLastIndex((w) => w.at <= now);
        const buttons = rows[index].children;
        if (k !== painted) {
          previous?.classList.remove("live");
          for (let j = 0; j < buttons.length; j++)
            buttons[j].classList.toggle("sung", j <= k);
          previous = buttons[k];
          painted = k;
        }
        if (previous) {
          const word = line.words[k];
          const fraction = Math.min(
            1,
            Math.max(0, (now - word.at) / Math.max(0.04, word.end - word.at)),
          );
          previous.style.setProperty("--fill", fraction * 100 + "%");
          previous.classList.toggle("live", fraction < 1);
        }
      }
      if (!player.paused) frame = requestAnimationFrame(draw);
    }
    function refresh() {
      cancelAnimationFrame(frame);
      draw();
    }
    const events = ["playing", "pause", "seeking", "seeked", "loadedmetadata"];
    events.forEach((e) => player.addEventListener(e, refresh));
    const observer = new ResizeObserver(() => {
      const row = rows[last];
      if (row && !manual)
        box.scrollTop =
          row.offsetTop - (box.clientHeight - row.offsetHeight) / 2;
    });
    observer.observe(box);
    refresh();
    return () => {
      observer.disconnect();
      events.forEach((e) => player.removeEventListener(e, refresh));
      cancelAnimationFrame(frame);
      previous?.classList.remove("live");
      rows[last]?.classList.remove("current");
    };
  }, [lines, manual, times, offset, audio]);
  function shift(n) {
    const value = Math.round(Math.max(-5, Math.min(5, n)) * 10) / 10;
    localStorage.setItem("offset:" + id, value);
    adjust(value);
  }
  return (
    <div className="verse">
      <div className="lyricbar">
        <label>
          {lyrics?.pending
            ? "Aligning vocals…"
            : lines.some((l) => !l.estimated)
              ? "Audio aligned"
              : "Estimated timing"}
        </label>
        {manual && (
          <button onClick={() => hold(false)} title="Follow lyrics">
            <LocateFixed /> Live
          </button>
        )}
        <button
          aria-pressed={times}
          title="Show word timestamps"
          onClick={() => showTimes(!times)}
        >
          <Timer />
          Times
        </button>
      </div>
      <div
        className={"lines" + (times ? " stamped" : "")}
        ref={viewport}
        onWheel={() => hold(true)}
        onTouchMove={() => hold(true)}
      >
        {!duration
          ? "Press play to start lyrics."
          : !lyrics
            ? "Finding lyrics…"
            : !lines.length
              ? "Synced lyrics unavailable for this recording."
              : lines.map((l, i) => (
                  <div className="lyricRow" key={i}>
                    {l.words.length
                      ? l.words.map((word, j) => (
                          <button
                            key={j}
                            title={
                              (l.estimated ? "Estimated " : "") + stamp(word.at)
                            }
                            onClick={() => {
                              hold(false);
                              seek(Math.max(0, word.at - offset));
                            }}
                          >
                            {word.text}
                            {times && <small>{stamp(word.at)}</small>}
                          </button>
                        ))
                      : "♪"}
                  </div>
                ))}
      </div>
      {!!lines.length && (
        <div className="offset">
          <button
            title="Delay lyrics by 0.1 seconds"
            onClick={() => shift(offset - 0.1)}
          >
            <Minus />
          </button>
          <button title="Reset timing" onClick={() => shift(0)}>
            Sync {offset > 0 ? "+" : ""}
            {offset.toFixed(1)}s
          </button>
          <button
            title="Advance lyrics by 0.1 seconds"
            onClick={() => shift(offset + 0.1)}
          >
            <Plus />
          </button>
        </div>
      )}
    </div>
  );
}
