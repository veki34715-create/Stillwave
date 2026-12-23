import { useEffect, useState } from "react";
import { parseScore } from "./score.js";

export function useScore(track, duration) {
  const id = track?.id,
    key = "score:" + id;
  const [sources, put] = useState({}),
    [choice, pick] = useState("Auto");
  useEffect(() => {
    let alive = true;
    const stop = new AbortController();
    const add = (name, data) => {
      if (alive) put((s) => ({ ...s, [name]: data }));
    };
    put({});
    pick(localStorage.getItem("source:" + id) || "Auto");
    if (!id || !duration) return;
    try {
      const raw = localStorage.getItem(key);
      if (raw) add("File", parseScore(raw, duration));
    } catch {}
    if (track.local) {
      add("Local", { lines: [] });
      return;
    }
    const params = new URLSearchParams({
      name: track.artists[0]?.name || "",
      title: track.name,
      duration: Math.round(duration),
    });
    const load = async (path) => {
      const r = await fetch("/api/" + path + "?" + params, {
        signal: stop.signal,
      });
      if (!r.ok) throw Error();
      return r.json();
    };
    load("score")
      .then(({ text }) => {
        if (!text) return;
        const data = parseScore(text, duration);
        const sung = data.lines.filter((l) => l.words.length);
        if (
          sung.length &&
          sung.at(-1).end <= duration + 4 &&
          sung.at(-1).end > duration * 0.65
        )
          add("AMLL", data);
      })
      .catch(() => {});
    (async () => {
      try {
        while (alive) {
          const result = await load("lyrics/" + id);
          add("LRCLIB", result);
          if (!result.pending) return;
          await new Promise((resolve) => setTimeout(resolve, 1300));
        }
      } catch {
        add("LRCLIB", { lines: [] });
      }
    })();
    return () => {
      alive = false;
      stop.abort();
    };
  }, [id, duration]);
  function select(name) {
    localStorage.setItem("source:" + id, name);
    pick(name);
  }
  async function upload(file) {
    if (!file || file.size > 512000) throw Error();
    const raw = await file.text(),
      data = parseScore(raw, duration);
    localStorage.setItem(key, raw);
    put((s) => ({ ...s, File: data }));
    select("File");
  }
  function forget() {
    localStorage.removeItem(key);
    put(({ File, ...s }) => s);
    select("Auto");
  }
  const active = sources[choice]
    ? choice
    : sources.File
      ? "File"
      : sources.AMLL
        ? "AMLL"
        : sources.Local
          ? "Local"
          : "LRCLIB";
  return {
    lyrics: sources[active],
    active,
    choice,
    sources,
    select,
    upload,
    forget,
  };
}
