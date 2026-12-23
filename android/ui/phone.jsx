import React, {
  useEffect as effect,
  useState as state,
  useRef as ref,
} from "react";
import { createRoot } from "react-dom/client";
import {
  House,
  Search,
  Library,
  UserRound,
  Star,
  X,
  AudioLines,
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Heart,
  Plus,
  ChevronDown,
  ChevronRight,
  Ellipsis,
  Music2,
  Repeat,
  Repeat1,
  Shuffle,
  ListMusic,
  MicVocal,
  Timer,
  ExternalLink,
  ArrowLeft,
  Check,
  Bookmark,
  FolderPlus,
  Cloud,
  Trash2,
  ArrowUpRight,
  Disc3,
} from "lucide-react";
import "@fontsource-variable/manrope";
import { Root, Account, useLibrary } from "../../cloud.jsx";
import Lyrics from "../../Lyrics.jsx";
import { parseScore } from "../../score.js";
import "./phone.css";

const native = window.Stillwave;
const cmd = (type, value = 0) => native.command(type, value);
const read = (key, d) => JSON.parse(localStorage.getItem(key) ?? "null") ?? d;
function saved(key, d) {
  const [x, set] = state(() => read(key, d));
  return [
    x,
    (v) => {
      set(v);
      localStorage.setItem(key, JSON.stringify(v));
    },
  ];
}
const fmt = (ms) => {
  const s = Math.floor((+ms || 0) / 1000);
  return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
};
function Wave() {
  return (
    <svg
      className="ribbons"
      viewBox="0 0 360 200"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="tint">
          <stop stopColor="#ff8daf" />
          <stop offset=".46" stopColor="#ffab98" />
          <stop offset="1" stopColor="#fff4e8" />
        </linearGradient>
      </defs>
      {Array.from({ length: 43 }, (_, i) => (
        <path
          key={i}
          d={
            "M-10 " +
            (180 + i) +
            " C106 " +
            (130 - i * 1.6) +
            " 150 " +
            (245 + i * 0.6) +
            " 232 " +
            (106 - i * 1.42) +
            " S330 " +
            (22 + i * 3.1) +
            " 375 " +
            (53 + i * 2.7)
          }
          stroke="url(#tint)"
          strokeWidth=".88"
          opacity={0.32 + i * 0.014}
          fill="none"
        />
      ))}
    </svg>
  );
}
function Cover({ t }) {
  const [bad, set] = state(false);
  effect(() => set(false), [t?.img]);
  const hue =
    [...(t?.name || "")].reduce((x, y) => x + y.charCodeAt(0), 0) % 360;
  return (
    <span className="art" style={{ "--h": hue }}>
      {t?.img && !bad ? (
        <img src={t.img} loading="lazy" alt="" onError={() => set(true)} />
      ) : (
        <Disc3 />
      )}
    </span>
  );
}
function Verse({ t, s, toast, online }) {
  const [sources, put] = state({}),
    [choice, pick] = state("Auto"),
    [loading, load] = state(false);
  const a = ref(new EventTarget()),
    key = "lyric:" + t.id;
  effect(() => {
    const p = a.current;
    p.currentTime = s.position / 1000;
    p.paused = !s.playing;
    p.dispatchEvent(new Event("seeked"));
  }, [s.position, s.playing]);
  effect(() => {
    const ctrl = new AbortController(),
      signal = ctrl.signal;
    const add = (name, data) => {
      if (!signal.aborted && data.lines?.length)
        put((prev) => ({ ...prev, [name]: data }));
    };
    const raw = localStorage.getItem(key);
    if (raw)
      try {
        add("File", parseScore(raw, s.duration / 1000));
      } catch {}
    if (!online || !s.duration) return;
    const params = new URLSearchParams({
      title: t.name,
      artist: t.artist,
      album: t.album || "",
      duration: Math.round(s.duration / 1000),
    });
    load(true);
    Promise.allSettled(
      ["lrc", "ttml", "qq"].map(async (type) => {
        const d = await (
          await fetch("/lyrics/" + type + "?" + params, { signal })
        ).json();
        const text =
          type === "lrc"
            ? d
                .filter(
                  (x) =>
                    x.syncedLyrics &&
                    Math.abs(x.duration - s.duration / 1000) < 4,
                )
                .sort(
                  (a, b) =>
                    Math.abs(a.duration - s.duration / 1000) -
                    Math.abs(b.duration - s.duration / 1000),
                )[0]?.syncedLyrics
            : d.lyrics;
        if (text)
          add(
            { lrc: "LRCLIB", ttml: "Better Lyrics", qq: "QQ Music" }[type],
            parseScore(text, s.duration / 1000),
          );
      }),
    ).finally(() => {
      if (!signal.aborted) load(false);
    });
    return () => ctrl.abort();
  }, [online, s.duration]);
  const active = sources[choice]
    ? choice
    : ["File", "Better Lyrics", "QQ Music", "LRCLIB"].find((x) => sources[x]) ||
      "Local";
  const score = {
    choice,
    select: pick,
    sources,
    active,
    loading,
    lyrics: sources[active] || { lines: [] },
    upload: async (f) => {
      if (!f || f.size > 512000) throw Error();
      const raw = await f.text(),
        data = parseScore(raw, s.duration / 1000);
      localStorage.setItem(key, raw);
      put({ ...sources, File: data });
      pick("File");
    },
    forget: () => {
      localStorage.removeItem(key);
      const { File, ...others } = sources;
      put(others);
      pick("Auto");
    },
  };
  return (
    <Lyrics
      audio={a}
      score={score}
      duration={s.duration / 1000}
      id={t.id}
      seek={
        t.source
          ? () => toast("Change playback position in " + t.source)
          : (n) => cmd("seek", n * 1000)
      }
      toast={toast}
    />
  );
}
function Follow({ close, online, allow, toast }) {
  const [session, setSession] = state(null);
  const [position, setPosition] = state(0);
  const [options, settings] = state(false);
  effect(() => {
    let last = 0,
      current;
    function tick(force = false) {
      if (document.hidden) return;
      const now = performance.now();
      if (force || !current || now - last >= 1000) {
        current = JSON.parse(native.follow());
        if (current.name)
          current.id =
            "follow:" +
            JSON.stringify([current.name, current.artist, current.duration]);
        last = now;
        setSession(current);
      }
      const elapsed = current.playing ? (now - last) * current.speed : 0;
      setPosition(
        Math.min(
          current.duration || Infinity,
          Math.max(0, (current.position || 0) + elapsed),
        ),
      );
    }
    const resume = () => tick(true);
    tick();
    const id = setInterval(tick, 120);
    document.addEventListener("visibilitychange", resume);
    return () => {
      clearInterval(id);
      document.removeEventListener("visibilitychange", resume);
    };
  }, []);
  const access = (
    <button className="hint" onClick={() => native.followSettings()}>
      <ExternalLink />
      <span>
        {session?.allowed
          ? "Manage notification access"
          : "Open notification access"}
        <small>Choose Stillwave lyrics in Android Settings.</small>
      </span>
    </button>
  );
  const prefs = (
    <button className="hint" onClick={() => allow(!online)}>
      <MicVocal />
      <span>
        Look up lyrics online
        <small>
          Share song metadata with Better Lyrics and LRCLIB when lyrics are
          open. Applies to local files too.
        </small>
      </span>
      {online ? <Check /> : "Off"}
    </button>
  );
  return (
    <section className="follow">
      <header>
        <button aria-label="Close Follow YouTube" onClick={close}>
          <ChevronDown />
        </button>
        <label>{session?.source || "Follow YouTube"}</label>
        <button aria-label="Follow settings" onClick={() => settings(!options)}>
          {options ? <X /> : <Ellipsis />}
        </button>
      </header>
      {!session ? (
        <p>Checking Android media sessions�</p>
      ) : options || !session.name ? (
        <div className="follow-info">
          <AudioLines size={42} />
          <h1>
            {options
              ? "Follow settings"
              : session.allowed
                ? "Waiting for a song"
                : "Follow YouTube"}
          </h1>
          <p>
            Start a song in YouTube Music or YouTube, then return here.
            Stillwave follows the title and timing Android shares. Audio and
            playback controls stay in the original app.
          </p>
          <p>
            Android requires broad notification access to see media sessions.
            Stillwave reads only YouTube media details while this screen is
            visible. It does not read your messages.
          </p>
          {access}
          {prefs}
          {options && (
            <button className="pill" onClick={() => settings(false)}>
              Done
            </button>
          )}
          <p>
            If playback stops when you switch apps, this screen cannot keep it
            running.
          </p>
        </div>
      ) : (
        <>
          <div className="caption">
            <Cover t={session} />
            <div>
              <h2>{session.name}</h2>
              <p>{session.artist || session.source}</p>
            </div>
          </div>
          {session.position < 0 || !session.duration ? (
            <p>Android isn�t sharing a timeline for this song.</p>
          ) : (
            <Verse
              key={session.id + online}
              t={session}
              s={{ ...session, position }}
              toast={toast}
              online={online}
            />
          )}
          <div className="follow-footer">
            <progress value={position} max={session.duration || 1} />
            <div className="times">
              <small>{fmt(position)}</small>
              <small>
                {session.playing ? "Playing" : "Paused"} in {session.source}
              </small>
              <small>{fmt(session.duration)}</small>
            </div>
            {!online && (
              <button className="hint" onClick={() => settings(true)}>
                <MicVocal />
                Online lyrics are off
                <ChevronRight />
              </button>
            )}
          </div>
        </>
      )}
    </section>
  );
}
function Phone({ user }) {
  const { field, status, copyGuest } = useLibrary(user);
  const [cloudLists] = field("lists"),
    [cloudLikes] = field("liked"),
    [cloudRecent] = field("recent");
  const [songs, refresh] = state(() => JSON.parse(native.library())),
    [s, update] = state(() => JSON.parse(native.state()));
  const [tab, go] = state("Home"),
    [following, follow] = state(false),
    [player, expand] = state(""),
    [sheet, show] = state(""),
    [query, search] = state(""),
    [msg, notify] = state(""),
    [menu, choose] = state(null),
    [name, type] = state(""),
    [group, groupBy] = state("Songs"),
    [adding, loading] = state(false);
  const [dismissed, setDismissed] = state(() => native.starDismissed()),
    dismiss = () => {
      native.dismissStar();
      setDismissed(true);
    },
    [likes, like] = saved("device-likes", []),
    [lists, edit] = saved("device-lists", []),
    [order, queue] = saved("device-queue", []),
    [recent, remember] = saved("device-recent", []),
    [marks, mark] = saved("device-marks", []),
    [online, allow] = saved("fetch-lyrics", false);
  const timer = ref(),
    scroll = ref(),
    jump = ref();
  const byId = new Map(songs.map((t) => [t.id, t]));
  const resolve = (ids) => ids.map((id) => byId.get(id)).filter(Boolean);
  const track = byId.get(s.id);
  const toast = (text) => {
    notify(text);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => notify(""), 3200);
  };
  effect(() => {
    let last = "";
    const poll = () => {
      if (document.hidden) return;
      const value = native.state();
      if (value !== last) {
        last = value;
        update(JSON.parse(value));
      }
    };
    const sync = () => {
      refresh(JSON.parse(native.library()));
      loading(false);
    };
    const busy = () => loading(true);
    const fail = () => {
      loading(false);
      toast("Could not read one or more files. Try another audio file.");
    };
    const browser = () => toast("No browser available");
    const events = {
      library: sync,
      adding: busy,
      unavailable: fail,
      noBrowser: browser,
      noSettings: () => toast("Find Notification access in Android Settings"),
    };
    Object.entries(events).forEach(([k, v]) => window.addEventListener(k, v));
    const id = setInterval(poll, 260);
    return () => {
      clearInterval(id);
      Object.entries(events).forEach(([k, v]) =>
        window.removeEventListener(k, v),
      );
    };
  }, []);
  effect(() => {
    if (s.error) toast(s.error);
  }, [s.error]);
  effect(() => {
    if (track && s.playing)
      remember(
        [track.id, ...recent.filter((id) => id !== track.id)].slice(0, 100),
      );
  }, [s.id, s.playing]);
  effect(() => {
    if (jump.current?.id === s.id && s.duration) {
      cmd("seek", jump.current.at);
      jump.current = null;
    }
  }, [s.id, s.duration, s.playing]);
  effect(() => {
    if (scroll.current) scroll.current.scrollTop = 0;
  }, [tab, group]);
  effect(() => {
    window.goBack = () => {
      if (following) follow(false);
      else if (sheet) show("");
      else if (player) expand(player === "player" ? "" : "player");
      else if (tab === "Library" && group !== "Songs") groupBy("Songs");
      else if (tab !== "Home") go("Home");
      else return false;
      return true;
    };
  });
  function play(arr, i = 0, at = 0) {
    if (!arr[i]) return;
    const ids = arr.map((t) => t.id);
    jump.current = at ? { id: ids[i], at } : null;
    queue(ids);
    native.start(JSON.stringify(ids), i);
    if (at && s.id === ids[i]) setTimeout(() => cmd("seek", at), 450);
  }
  function external(t) {
    if (!t?.id?.match(/^[\w-]{11}$/)) return;
    follow(true);
    native.online(t.id);
  }
  const heart = (t) => (
    <button
      aria-label="Like"
      className={likes.includes(t.id) ? "accent" : ""}
      onClick={() =>
        like(
          likes.includes(t.id)
            ? likes.filter((x) => x !== t.id)
            : [t.id, ...likes],
        )
      }
    >
      <Heart fill={likes.includes(t.id) ? "currentColor" : "none"} />
    </button>
  );
  const add = (
    <button className="pill" disabled={adding} onClick={() => native.choose()}>
      <Plus />
      {adding ? "Adding…" : "Add music"}
    </button>
  );
  const empty = (
    <div className="empty">
      <Music2 />
      <h3>Your library starts here</h3>
      <p>
        Choose audio files from your phone. The originals stay where they are.
      </p>
      {add}
    </div>
  );
  function rows(arr, cloud = false) {
    return arr.map((t, i) => (
      <div className={"row " + (s.id === t.id ? "active" : "")} key={t.id + i}>
        <button
          className="item"
          onClick={() => (cloud ? external(t) : play(arr, i))}
        >
          <Cover t={t} />
          <span>
            <b>{t.name}</b>
            <small>
              {cloud ? t.artists?.map((x) => x.name).join(", ") : t.artist}
            </small>
          </span>
          {cloud ? (
            <ArrowUpRight />
          ) : s.id === t.id && s.playing ? (
            <AudioLines />
          ) : (
            <small>{fmt(t.duration)}</small>
          )}
        </button>
        {!cloud && (
          <button
            aria-label={"Options for " + t.name}
            onClick={() => {
              choose(t);
              show("options");
            }}
          >
            <Ellipsis />
          </button>
        )}
      </div>
    ));
  }
  const bookmarks = marks.filter((x) => byId.has(x.id));
  const moments = bookmarks.map((m, i) => (
    <div className="row" key={m.id + i}>
      <button className="item" onClick={() => play([byId.get(m.id)], 0, m.at)}>
        <Cover t={byId.get(m.id)} />
        <span>
          <b>{byId.get(m.id).name}</b>
          <small>{fmt(m.at)}</small>
        </span>
        <Play />
      </button>
      <button
        aria-label="Remove moment"
        onClick={() => mark(marks.filter((x) => x !== m))}
      >
        <X />
      </button>
    </div>
  ));
  const library =
    group === "Liked"
      ? resolve(likes)
      : group === "Recent"
        ? resolve(recent)
        : group === "Songs"
          ? songs
          : resolve(lists.find((l) => l.id === group)?.ids || []);
  const filtered = songs.filter((t) =>
    [t.name, t.artist, t.album]
      .join(" ")
      .toLowerCase()
      .includes(query.trim().toLowerCase()),
  );
  const recentTracks = resolve(recent),
    hero = recentTracks[0] || songs[0];
  const controls = (
    <div className="transport">
      <button
        aria-label="Shuffle"
        className={s.shuffle ? "accent" : ""}
        onClick={() => cmd("shuffle")}
      >
        <Shuffle />
      </button>
      <button aria-label="Previous" onClick={() => cmd("prev")}>
        <SkipBack />
      </button>
      <button
        className="toggle"
        aria-label="Play or pause"
        onClick={() => cmd("toggle")}
      >
        {s.playing || s.loading ? <Pause /> : <Play />}
      </button>
      <button aria-label="Next" onClick={() => cmd("next")}>
        <SkipForward />
      </button>
      <button
        aria-label="Repeat"
        className={s.loop ? "accent" : ""}
        onClick={() => cmd("repeat")}
      >
        {s.loop === 2 ? <Repeat1 /> : <Repeat />}
      </button>
    </div>
  );
  const recommend = !dismissed && (
    <div className="star">
      <span>
        <Star />
      </span>
      <div>
        <b>Enjoying Stillwave?</b>
        <p>Star the project and follow official releases on GitHub.</p>
        <button
          onClick={() => {
            native.github(false);
            dismiss();
          }}
        >
          Star on GitHub <ArrowUpRight />
        </button>
      </div>
      <button aria-label="Dismiss GitHub prompt" onClick={() => dismiss()}>
        <X />
      </button>
    </div>
  );
  return (
    <div className="phone">
      <main ref={scroll}>
        {tab === "Home" ? (
          <>
            <header>
              <span className="brand">
                <AudioLines />
                Stillwave
              </span>
              <button aria-label="My profile" onClick={() => go("You")}>
                <UserRound />
              </button>
            </header>
            <section className={"hero " + (hero ? "filled" : "")}>
              <Wave />
              {hero && <Cover t={hero} />}
              <div>
                <label>{hero ? "Jump back in" : "Your music, on the go"}</label>
                <h1>
                  {hero ? (
                    hero.name
                  ) : (
                    <>
                      Make it
                      <br />
                      yours.
                    </>
                  )}
                </h1>
                {hero ? (
                  <button
                    className="pill"
                    onClick={() =>
                      play(recentTracks.length ? recentTracks : songs)
                    }
                  >
                    <Play />
                    Play
                  </button>
                ) : (
                  add
                )}
              </div>
            </section>
            <div className="panes">
              {[
                ["Liked", Heart, likes.length],
                ["Recent", AudioLines, recentTracks.length],
                ["Moments", Bookmark, bookmarks.length],
              ].map(([k, I, n]) => (
                <button
                  key={k}
                  onClick={() => {
                    groupBy(k);
                    go("Library");
                  }}
                >
                  <I />
                  <b>{k}</b>
                  <small>{n}</small>
                </button>
              ))}
            </div>
            <button className="hint" onClick={() => follow(true)}>
              <MicVocal />
              <span>
                Follow YouTube
                <small>
                  See synced lyrics for the song playing on your phone
                </small>
              </span>
              <ChevronRight />
            </button>
            {recommend}
            <div className="heading">
              <h2>On this phone</h2>
              <button
                aria-label="Library"
                onClick={() => {
                  groupBy("Songs");
                  go("Library");
                }}
              >
                <ChevronRight />
              </button>
            </div>
            {songs.length ? (
              rows(songs.slice(0, 10))
            ) : (
              <button className="hint" onClick={() => native.choose()}>
                <FolderPlus />
                <span>
                  <b>Choose audio files</b>
                  <small>MP3, AAC, FLAC, WAV and more</small>
                </span>
                <ChevronRight />
              </button>
            )}
          </>
        ) : tab === "Library" ? (
          <>
            <header>
              <h1>Library</h1>
              {add}
            </header>
            <div className="chips">
              {[
                "Songs",
                "Liked",
                "Recent",
                "Moments",
                "Playlists",
                "Cloud",
              ].map((k) => (
                <button
                  className={group === k ? "selected" : ""}
                  key={k}
                  onClick={() => groupBy(k)}
                >
                  {k}
                </button>
              ))}
            </div>
            {group === "Cloud" ? (
              user ? (
                <>
                  <p>
                    Desktop playlists open in YouTube Music. Files on this phone
                    stay local.
                  </p>
                  {[
                    ["Liked songs", cloudLikes],
                    ["Recently played", cloudRecent],
                    ...(cloudLists || []).map((l) => [l.name, l.songs]),
                  ].map(([title, items], i) => (
                    <details key={i}>
                      <summary>
                        {title} · {items.length}
                      </summary>
                      {rows(items, true)}
                    </details>
                  ))}
                </>
              ) : (
                <button className="pill" onClick={() => go("You")}>
                  Sign in to sync
                </button>
              )
            ) : group === "Playlists" ? (
              <>
                <button
                  className="hint"
                  onClick={() => {
                    choose(null);
                    show("new");
                  }}
                >
                  <Plus />
                  New playlist
                </button>
                {lists.map((l) => (
                  <button
                    key={l.id}
                    className="hint"
                    onClick={() => groupBy(l.id)}
                  >
                    <ListMusic />
                    {l.name}
                    <small>{l.ids.length}</small>
                  </button>
                ))}
              </>
            ) : group === "Moments" ? (
              moments.length ? (
                moments
              ) : (
                <p>Tap the bookmark in Now playing to save a moment.</p>
              )
            ) : (
              <>
                {lists.some((l) => l.id === group) && (
                  <button className="hint" onClick={() => groupBy("Playlists")}>
                    <ArrowLeft />
                    {lists.find((l) => l.id === group).name}
                  </button>
                )}
                {library.length ? (
                  rows(library)
                ) : songs.length ? (
                  <p>Use a song’s menu to add it here.</p>
                ) : (
                  empty
                )}
              </>
            )}
          </>
        ) : tab === "Search" ? (
          <>
            <h1>Search</h1>
            <input
              autoFocus
              type="search"
              value={query}
              onChange={(e) => search(e.target.value)}
              placeholder="Songs, artists or albums"
              maxLength="180"
            />
            {query.trim() && (
              <button
                className="hint"
                onClick={() => {
                  follow(true);
                  native.search(query);
                }}
              >
                <ExternalLink />
                Search YouTube Music
              </button>
            )}
            {filtered.length ? (
              rows(filtered)
            ) : (
              <p>No matching files on this phone.</p>
            )}
          </>
        ) : (
          <>
            <h1>You</h1>
            <Account user={user} status={status} copyGuest={copyGuest} />
            <p>
              Cloud sync covers your desktop library. Local audio, likes,
              playlists and bookmarks stay on this phone.
            </p>
            <h2>Preferences</h2>
            <button className="hint" onClick={() => allow(!online)}>
              <MicVocal />
              <span>
                Look up lyrics online
                <small>
                  Send song metadata to Better Lyrics and LRCLIB when opening
                  Lyrics.
                </small>
              </span>
              {online ? <Check /> : "Off"}
            </button>
            <button className="hint" onClick={() => native.github(false)}>
              <Star />
              Star Stillwave on GitHub
              <ExternalLink />
            </button>
            <button className="hint" onClick={() => native.github(true)}>
              <Cloud />
              Official releases
              <ExternalLink />
            </button>
            <p>Stillwave · Android 1.5.1</p>
          </>
        )}
      </main>
      {following && (
        <Follow
          close={() => follow(false)}
          online={online}
          allow={allow}
          toast={toast}
        />
      )}
      {track && (
        <div className="mini">
          <button className="item" onClick={() => expand("player")}>
            <Cover t={track} />
            <span>
              <b>{track.name}</b>
              <small>{track.artist}</small>
            </span>
          </button>
          <button aria-label="Play or pause" onClick={() => cmd("toggle")}>
            {s.playing || s.loading ? <Pause /> : <Play />}
          </button>
          <button aria-label="Next" onClick={() => cmd("next")}>
            <SkipForward />
          </button>
          <i style={{ width: (s.position / (s.duration || 1)) * 100 + "%" }} />
        </div>
      )}
      <nav>
        {[
          ["Home", House],
          ["Search", Search],
          ["Library", Library],
          ["You", UserRound],
        ].map(([k, I]) => (
          <button
            key={k}
            className={k === tab ? "accent" : ""}
            onClick={() => go(k)}
          >
            <I />
            {k}
          </button>
        ))}
      </nav>
      {player && track && (
        <section className="full">
          <header>
            <button aria-label="Minimize" onClick={() => expand("")}>
              <ChevronDown />
            </button>
            <label>
              {player === "lyrics"
                ? "Lyrics"
                : player === "queue"
                  ? "Up next"
                  : "Now playing"}
            </label>
            <button aria-label="Timer and speed" onClick={() => show("timer")}>
              <Timer />
            </button>
          </header>
          {player === "lyrics" ? (
            <Verse
              key={track.id}
              s={s}
              t={track}
              toast={toast}
              online={online}
            />
          ) : player === "queue" ? (
            <div className="upnext">{rows(resolve(order))}</div>
          ) : (
            <div className="album">
              <Cover t={track} />
            </div>
          )}
          <div className="caption">
            <div>
              <h2>{track.name}</h2>
              <p>{track.artist}</p>
            </div>
            {heart(track)}
          </div>
          <input
            aria-label="Seek"
            type="range"
            min="0"
            max={s.duration || 1}
            value={s.position || 0}
            onChange={(e) => cmd("seek", +e.target.value)}
          />
          <div className="times">
            <small>{fmt(s.position)}</small>
            <small>{fmt(s.duration)}</small>
          </div>
          {controls}
          <div className="tools">
            <button
              onClick={() => expand(player === "lyrics" ? "player" : "lyrics")}
            >
              <MicVocal />
              {player === "lyrics" ? "Cover" : "Lyrics"}
            </button>
            <button
              onClick={() => {
                mark(
                  [{ id: track.id, at: s.position }, ...marks].slice(0, 200),
                );
                toast("Saved in Moments");
              }}
            >
              <Bookmark />
              Save
            </button>
            <button
              onClick={() => expand(player === "queue" ? "player" : "queue")}
            >
              <ListMusic />
              {player === "queue" ? "Cover" : "Queue"}
            </button>
          </div>
        </section>
      )}
      {sheet && (
        <div className="shade" onClick={() => show("")}>
          <section className="sheet" onClick={(e) => e.stopPropagation()}>
            <header>
              <h2>
                {sheet === "timer"
                  ? "Playback"
                  : sheet === "new"
                    ? "New playlist"
                    : menu?.name}
              </h2>
              <button aria-label="Close" onClick={() => show("")}>
                <X />
              </button>
            </header>
            {sheet === "timer" ? (
              <>
                <p>Playback speed</p>
                <div className="chips">
                  {[0.75, 1, 1.25, 1.5, 2].map((n) => (
                    <button
                      key={n}
                      className={s.speed === n ? "selected" : ""}
                      onClick={() => cmd("speed", n)}
                    >
                      {n}×
                    </button>
                  ))}
                </div>
                <p>
                  Sleep timer{" "}
                  {s.until ? "· " + new Date(s.until).toLocaleTimeString() : ""}
                </p>
                <div className="chips">
                  {[0, 15, 30, 60].map((n) => (
                    <button
                      key={n}
                      onClick={() => {
                        cmd("sleep", n);
                        show("");
                      }}
                    >
                      {n ? n + " min" : "Off"}
                    </button>
                  ))}
                </div>
              </>
            ) : sheet === "new" ? (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!name.trim()) return;
                  edit([
                    ...lists,
                    {
                      name: name.trim(),
                      id: crypto.randomUUID(),
                      ids: menu ? [menu.id] : [],
                    },
                  ]);
                  type("");
                  show("");
                }}
              >
                <input
                  required
                  autoFocus
                  value={name}
                  onChange={(e) => type(e.target.value)}
                  placeholder="Playlist name"
                  maxLength="80"
                />
                <button className="pill">Create</button>
              </form>
            ) : (
              <>
                <div className="row">
                  {heart(menu)}
                  {likes.includes(menu.id) ? "Liked" : "Like song"}
                </div>
                <p>Playlists</p>
                {lists.map((l) => (
                  <button
                    className="hint"
                    key={l.id}
                    onClick={() => {
                      edit(
                        lists.map((x) =>
                          x === l
                            ? {
                                ...l,
                                ids: l.ids.includes(menu.id)
                                  ? l.ids.filter((i) => i !== menu.id)
                                  : [...l.ids, menu.id],
                              }
                            : x,
                        ),
                      );
                      show("");
                    }}
                  >
                    {l.ids.includes(menu.id) ? <Check /> : <Plus />}
                    {l.name}
                  </button>
                ))}
                <button className="hint" onClick={() => show("new")}>
                  <Plus />
                  New playlist
                </button>
                <button
                  className="hint"
                  onClick={() => {
                    if (order.includes(menu.id)) {
                      cmd("close");
                      expand("");
                    }
                    native.remove(menu.id);
                    like(likes.filter((x) => x !== menu.id));
                    edit(
                      lists.map((l) => ({
                        ...l,
                        ids: l.ids.filter((i) => i !== menu.id),
                      })),
                    );
                    show("");
                    toast("Removed from library. File kept.");
                  }}
                >
                  <Trash2 />
                  Remove from library
                </button>
              </>
            )}
          </section>
        </div>
      )}
      {msg && <div role="status">{msg}</div>}
    </div>
  );
}
createRoot(document.getElementById("root")).render(<Root App={Phone} />);
