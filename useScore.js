import { useEffect, useState } from "react";
import { parseScore } from "./score.js";

const catalogs = {
  ttml: "Better Lyrics",
  qq: "QQ Music",
  kugou: "KuGou",
  youtube: "YouTube Music",
  netease: "NetEase",
  ovh: "Lyrics.ovh",
};
export function useScore(track, duration, opened) {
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
  const [loading, setLoading] = useState(false);
  useEffect(() => {
    if (!id || !duration || track.local || !opened) return;
    const stop = new AbortController(),
      { signal } = stop;
    const params = new URLSearchParams({
      name: track.artists[0]?.name || "",
      title: track.name,
      duration: Math.round(duration),
      album: track.album?.name || "",
    });
    const tasks = Object.entries(catalogs);
    const preferred = localStorage.getItem("source:" + id);
    tasks.sort(
      (a, b) => Number(b[1] === preferred) - Number(a[1] === preferred),
    );
    async function worker() {
      while (tasks.length && !signal.aborted) {
        const [key, name] = tasks.shift();
        try {
          const r = await fetch(
            "/api/provider/" + key + "/" + id + "?" + params,
            { signal },
          );
          const raw = await r.json();
          if (signal.aborted || (!raw.lines && !raw.text)) continue;
          const data = raw.lines
            ? raw
            : raw.plain
              ? {
                  plain: true,
                  lines: raw.text
                    .split(/\r?\n/)
                    .map((text) => ({ text, at: 0 })),
                }
              : parseScore(raw.text, duration);
          if (!data.lines?.length) continue;
          const sung = data.lines.filter((l) => l.text?.trim());
          if (!sung.length || (!data.plain && sung.at(-1).at > duration + 3))
            continue;
          const entry = { ...data, credit: raw.credit };
          put((s) => ({ ...s, [name]: entry }));
        } catch {}
      }
    }
    setLoading(true);
    Promise.all([worker(), worker(), worker()]).finally(() => {
      if (!signal.aborted) setLoading(false);
    });
    return () => {
      stop.abort();
      setLoading(false);
    };
  }, [id, duration, opened]);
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
  const ranked = [
    "File",
    "AMLL",
    "Better Lyrics",
    "QQ Music",
    "NetEase",
    "LRCLIB",
    "YouTube Music",
    "KuGou",
    "Lyrics.ovh",
    "Local",
  ];
  const full = (x) => sources[x]?.lines?.some((l) => l.words?.length);
  const timed = (x) => sources[x]?.lines?.length && !sources[x].plain;
  const active = sources[choice]?.lines.length
    ? choice
    : sources.File
      ? "File"
      : ranked.find(full) ||
        ranked.find(timed) ||
        ranked.find((x) => sources[x]?.lines?.length) ||
        (track?.local ? "Local" : "LRCLIB");
  return {
    loading,
    lyrics: sources[active],
    active,
    choice,
    sources,
    select,
    upload,
    forget,
  };
}
