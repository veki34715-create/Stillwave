import React, { useState, useEffect, useRef } from "react";
import { X, Plus, Check, Search } from "lucide-react";

export function Cover({ item }) {
  const [step, set] = useState(0);
  const urls = [
    item.img,
    item.id?.length === 11
      ? "https://i.ytimg.com/vi/" + item.id + "/hqdefault.jpg"
      : null,
    "/cover.svg",
  ].filter(Boolean);
  useEffect(() => set(0), [item.id, item.img]);
  return (
    <img
      loading="lazy" decoding="async"
      alt=""
      style={{
        "--artHue":
          (item.name || "").split("").reduce((n, c) => n + c.charCodeAt(0), 0) %
          360,
      }}
      src={urls[Math.min(step, urls.length - 1)]}
      onError={() => {
        if (step < urls.length - 1) set(step + 1);
      }}
    />
  );
}
async function post(name, data, signal) {
  const res = await fetch("/api/" + name, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
    signal,
  });
  if (!res.ok)
    throw Error(
      "Use a full public Spotify, YouTube, Apple Music or SoundCloud playlist URL. Private or unavailable playlists can’t be read.",
    );
  return res.json();
}
export function ImportList({ close, save }) {
  const [url, setUrl] = useState(""),
    [name, title] = useState(""),
    [items, set] = useState([]),
    [status, message] = useState(""),
    [busy, loading] = useState(false),
    [filter, toggle] = useState(false);
  const ctrl = useRef(new AbortController());
  useEffect(() => () => ctrl.current.abort(), []);
  function update(i, patch) {
    set((prev) => prev.map((r, j) => (i === j ? { ...r, ...patch } : r)));
  }
  async function match(t, i) {
    update(i, { searching: true });
    try {
      const d = await post("match", t, ctrl.current.signal);
      update(i, {
        ...d,
        pick: d.exact ? d.options[0] : null,
        searching: false,
        failed: false,
      });
    } catch {
      update(i, { options: [], failed: true, searching: false });
    }
  }
  async function load(e) {
    e.preventDefault();
    loading(true);
    message("");
    try {
      const d = await post("import", { url: url.trim() }, ctrl.current.signal);
      title(d.name);
      set(d.tracks.map((t) => ({ t, searching: true })));
      let pos = 0;
      async function worker() {
        while (pos < d.tracks.length && !ctrl.current.signal.aborted) {
          let i = pos++;
          const direct = d.tracks[i].direct;
          if (direct)
            update(i, {
              pick: direct,
              options: [direct],
              exact: true,
              searching: false,
            });
          else await match(d.tracks[i], i);
        }
      }
      await Promise.all([worker(), worker(), worker()]);
    } catch (e) {
      message(e.message);
    } finally {
      loading(false);
    }
  }
  const selected = items.filter((x) => x.pick);
  const pending = items.filter((x) => x.searching).length;
  return (
    <div className="veil">
      <div className="importer" role="dialog" aria-label="Import playlist">
        <header>
          <h2>Import playlist</h2>
          <button aria-label="Close import" onClick={close}>
            <X />
          </button>
        </header>
        {!items.length ? (
          <>
            <p>
              Paste a public playlist link from Spotify, YouTube, Apple Music or
              SoundCloud.
            </p>
            <label className="outline">
              Open a Stillwave playlist file
              <input
                hidden
                type="file"
                accept=".stillwave,.json"
                onChange={async (e) => {
                  try {
                    const file = e.target.files[0];
                    if (!file || file.size > 2e6) throw Error();
                    const data = JSON.parse(await file.text());
                    if (
                      data.format !== "stillwave1" ||
                      !Array.isArray(data.songs) ||
                      !data.songs.length ||
                      data.songs.length > 3000
                    )
                      throw Error();
                    const rows = data.songs.map(({ id, name, artist }) => {
                      if (
                        typeof id !== "string" ||
                        !/^[a-zA-Z0-9_-]{11}$/.test(id) ||
                        typeof name !== "string" ||
                        typeof artist !== "string"
                      )
                        throw Error();
                      const pick = {
                        id,
                        name: name.slice(0, 250),
                        artists: [{ name: artist.slice(0, 150) }],
                      };
                      return {
                        t: { title: pick.name, artist: pick.artists[0].name },
                        pick,
                        options: [pick],
                        exact: true,
                        searching: false,
                      };
                    });
                    title(String(data.name || "Shared playlist").slice(0, 100));
                    set(rows);
                  } catch {
                    message("Invalid playlist file");
                  }
                }}
              />
            </label>
            <form onSubmit={load}>
              <input
                aria-label="Playlist link"
                type="url"
                required
                value={url}
                placeholder="https://…"
                onChange={(e) => setUrl(e.target.value)}
              />
              <button className="primary" disabled={busy}>
                {busy ? "Reading…" : "Find songs"}
              </button>
            </form>
            {status && <p role="alert">{status}</p>}
          </>
        ) : (
          <>
            <input
              aria-label="Playlist name"
              value={name}
              onChange={(e) => title(e.target.value)}
            />
            <p>
              {items.length} songs visible on the public page ·{" "}
              {selected.length} selected · {pending} checking
            </p>
            <progress max={items.length} value={items.length - pending} />
            <button className="link" onClick={() => toggle(!filter)}>
              {filter ? "Show all songs" : "Review uncertain matches"}
            </button>
            <div className="matches">
              {items.map(
                ({ t, pick, options, searching, exact, failed, query }, i) =>
                  filter && exact ? null : (
                    <div className="match" key={i}>
                      <strong>
                        {i + 1}. {t.title} · {t.artist}
                      </strong>
                      {searching ? (
                        <small>Checking…</small>
                      ) : (
                        <>
                          <small>
                            {failed
                              ? "Search failed. Try again."
                              : exact
                                ? "Matched"
                                : pick
                                  ? "Substitute selected"
                                  : options.length
                                    ? "No exact match. Choose a similar song or leave it out."
                                    : "No match. Search for another song or leave it out."}
                          </small>
                          {(exact ? options.slice(0, 1) : options).map((o) => (
                            <button
                              key={o.id}
                              data-active={pick === o}
                              onClick={() =>
                                update(i, { pick: pick === o ? null : o })
                              }
                            >
                              <Cover item={o} />
                              <span>
                                {o.name} ·{" "}
                                {o.artists.map((a) => a.name).join(", ")}
                              </span>
                              {o.duration}
                              {pick === o ? <Check /> : <Plus />}
                            </button>
                          ))}
                          {!exact && (
                            <form
                              onSubmit={(e) => {
                                e.preventDefault();
                                match(
                                  { title: query || t.title, artist: "" },
                                  i,
                                );
                              }}
                            >
                              <input
                                placeholder="Search for a substitute"
                                value={query ?? ""}
                                onChange={(e) =>
                                  update(i, { query: e.target.value })
                                }
                              />
                              <button aria-label="Search alternative">
                                <Search />
                              </button>
                            </form>
                          )}
                        </>
                      )}
                    </div>
                  ),
              )}
            </div>
            <div className="actions">
              <button
                className="primary"
                disabled={!selected.length || pending > 0 || !name.trim()}
                onClick={() =>
                  save({
                    id: crypto.randomUUID(),
                    name: name.trim(),
                    songs: selected.map((x) => x.pick),
                  })
                }
              >
                Import {selected.length} songs
              </button>
              <button onClick={close}>Cancel</button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
export function NewList({ close, save, initial }) {
  const [name, set] = useState(initial || "");
  return (
    <div className="veil">
      <div className="importer">
        <header>
          <h2>{initial ? "Rename playlist" : "New playlist"}</h2>
          <button onClick={close} aria-label="Close">
            <X />
          </button>
        </header>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (name.trim()) save(name.trim());
          }}
        >
          <input
            autoFocus
            placeholder="Playlist name"
            value={name}
            onChange={(e) => set(e.target.value)}
            maxLength={100}
          />
          <button className="primary" disabled={!name.trim()}>
            {initial ? "Save" : "Create"}
          </button>
        </form>
      </div>
    </div>
  );
}
