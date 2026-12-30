import {
  Bookmark,
  BookmarkCheck,
  Repeat2,
  CornerDownRight,
} from "lucide-react";
import TrackWindow from "./TrackWindow.jsx";
import { useOffline } from "./offline.js";
import { Download, FolderOpen } from "lucide-react";
import { useScore } from "./useScore.js";
import { Studio, useSound } from "./Studio.jsx";
import { Social } from "./Social.jsx";
import {
  Users,
  Link2,
  Radio,
  ArrowUp,
  ArrowDown,
  PictureInPicture2,
  PlaySquare,
  SlidersHorizontal,
} from "lucide-react";
import Lyrics from "./Lyrics.jsx";
import { Account, Root, useLibrary } from "./cloud.jsx";
import { Cover, ImportList, NewList } from "./library.jsx";
import React, {
  useState as state,
  useEffect as effect,
  useRef as ref,
} from "react";
import { createRoot } from "react-dom/client";
import {
  House,
  Compass,
  Heart,
  History,
  Disc3,
  MicVocal,
  Plus,
  ChevronLeft,
  ChevronRight,
  Search,
  Moon,
  Sun,
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Shuffle,
  Repeat,
  Repeat1,
  Volume2,
  VolumeX,
  ListMusic,
  Maximize2,
  Minimize2,
  Ellipsis,
  Music2,
  X,
  Check,
  ArrowUpRight,
  LoaderCircle,
  AudioLines,
  Trash2,
  ListPlus,
  Menu,
  Settings2,
  Import,
} from "lucide-react";
import "@fontsource-variable/manrope";
import "./style.css";
import "./friends.css";
import { shuffled, uniqueQueue } from "./queue.js";
import { Undo2, Copy, Timer, CopyMinus } from "lucide-react";

const get = async (path, signal) => {
  let r = await fetch("/api/" + path, { signal });
  if (!r.ok) throw Error("Unavailable");
  return r.json();
};

const hints = new Map();
async function warm(t, buffer = false, urgent = false, metadata = false) {
  if (!t?.id || t.local) return true;
  if (!buffer && hints.get(t.id) > Date.now()) return true;
  try {
    const res = await fetch(
      "/api/" +
        (buffer ? "next/" : "warm/") +
        t.id +
        (urgent ? "?urgent=true" : metadata ? "?metadata=1" : ""),
      { priority: urgent ? "high" : "low" },
    );
    if (!res.ok) return false;
    if (buffer) return true;
    const { accepted } = await res.json();
    if (accepted) {
      if (hints.size >= 24) hints.delete(hints.keys().next().value);
      hints.set(t.id, Date.now() + 45000);
    }
    return accepted;
  } catch {
    return false;
  }
}
let intent, lastPrime = 0;
function primeSearch() {
  if (Date.now() - lastPrime < 4000) return;
  lastPrime = Date.now();
  fetch("/api/prime", { priority: "low" }).catch(() => {});
}
function anticipate(t) {
  return {
    "data-warm-id": t.local ? undefined : t.id,
    onMouseEnter: () => {
      clearTimeout(intent);
      intent = setTimeout(() => warm(t, false, true), 120);
    },
    onMouseLeave: () => clearTimeout(intent),
    onFocus: () => warm(t, false, true),
    onPointerDown: () => warm(t, false, true),
  };
}
const fmt = (n) =>
  Math.floor((n || 0) / 60) +
  ":" +
  String(Math.floor((n || 0) % 60)).padStart(2, "0");
const nav = [
  ["Home", House],
  ["Discover", Compass],
  ["Liked Songs", Heart],
  ["Recently Played", History],
  ["Saved moments", Bookmark],
  ["On this device", Download],
  ["Albums", Disc3],
  ["Artists", MicVocal],
];
const has = (list, t) => list.some((x) => x.id === t?.id);
const without = (list, t) => list.filter((x) => x.id !== t.id);
const flip = (list, t) => (has(list, t) ? without(list, t) : [t, ...list]);
function decodeRoute(value) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

// Keep the audio element and transport mounted if a catalog component fails.
class Recovery extends React.Component {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div
        role="alert"
        style={{
          padding: 32,
          color: "var(--fg,#19191c)",
          fontFamily: "system-ui",
        }}
      >
        <h2>
          {this.props.home
            ? "This page couldn't be displayed"
            : "Stillwave couldn't open"}
        </h2>
        <p>
          {this.props.home
            ? "You can keep listening and open another page."
            : "Try restarting at Home."}
        </p>
        {this.props.home && (
          <button className="primary" onClick={this.props.home}>
            Go home
          </button>
        )}
        <button
          className="outline"
          onClick={() => {
            history.replaceState(null, "", "#Home");
            location.reload();
          }}
        >
          Reload Stillwave
        </button>
      </div>
    );
  }
}
function CatalogPage({ render }) {
  return render();
}
function saved(key, initial) {
  const [val, set] = state(() => {
    try {
      const value = JSON.parse(localStorage.getItem(key) ?? "null");
      if (
        value == null ||
        typeof value !== typeof initial ||
        Array.isArray(value) !== Array.isArray(initial)
      )
        return initial;
      if (key === "vol") return Math.max(0, Math.min(1, value));
      if (key === "sound-v1")
        return {
          ...initial,
          ...value,
          rate: Number.isFinite(value.rate) ? value.rate : 1,
          eq:
            Array.isArray(value.eq) &&
            value.eq.length === 5 &&
            value.eq.every(Number.isFinite)
              ? value.eq
              : initial.eq,
        };
      return value;
    } catch {
      return initial;
    }
  });
  effect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(val));
    } catch {
      console.warn("Could not save this preference.");
    }
  }, [key, val]);
  return [val, set];
}
function B({ label, i: I, active = false, onClick, children, ...rest }) {
  return (
    <button
      aria-label={label}
      title={label}
      onClick={onClick}
      data-active={active}
      {...rest}
    >
      {I && <I />}
      {children}
    </button>
  );
}
function Rail({ title, children }) {
  const row = ref();
  const shift = (d) =>
    row.current.scrollBy({
      left: d * (row.current.clientWidth + 20),
      behavior: "smooth",
    });
  return (
    <section>
      <header>
        <h2>{title}</h2>
        <B
          label={"Previous " + title}
          i={ChevronLeft}
          onClick={() => shift(-1)}
        />
        <B label={"Next " + title} i={ChevronRight} onClick={() => shift(1)} />
      </header>
      <div ref={row} className="rail">
        {children}
      </div>
    </section>
  );
}
// Keep playback ticks local so browsing, lyrics and library trees stay mounted
// without rerendering on each media timeupdate.
function PlayerClock({ clock, children }) {
  const [time, setTime] = state(0);
  React.useImperativeHandle(clock, () => setTime, []);
  return children(time);
}

function LoadingStatus({ stage }) {
  const [seconds, elapsed] = state(0);
  effect(() => {
    const start = Date.now();
    const id = setInterval(() => elapsed(Math.floor((Date.now() - start) / 1000)), 1000);
    return () => clearInterval(id);
  }, []);
  return <small>{stage}… {seconds}s</small>;
}

function App({ user }) {
  const { field, status, copyGuest } = useLibrary(user);
  const [importing, importOpen] = state(false),
    [creating, create] = state(null);
  const [expanded, expand] = state(false);
  const [home, setHome] = state(() => {
      try {
        const d = JSON.parse(localStorage.getItem("home-v1"));
        if (d?.songs?.length && d.artists?.length) return d;
      } catch {}
      return { songs: [], artists: [] };
    }),
    [page, setPage] = state(
      location.hash.startsWith("#search/")
        ? location.hash.slice(1)
        : location.hash.slice(1).replaceAll("%20", " ") || "Home",
    ),
    [result, setResult] = state(null),
    // A route changes before effects run. Never render a previous route's payload.
    data = result?.page === page ? result.data : null,
    [error, fail] = state(""),
    [query, setQ] = state(""),
    [slide, setSlide] = state(0),
    [mobile, setMobile] = state(false);
  const [likes, like] = field("liked"),
    [recent, remember] = field("recent"),
    [following, follow] = field("following"),
    [albums, save] = field("albums"),
    [lists, edit] = field("lists"),
    [dark, theme] = saved("dark", false),
    [vol, setVolume] = saved("vol", 0.72);
  const sessionKey = "queue:" + (user?.id || "guest");
  const [restored] = state(() => {
    try {
      const q = JSON.parse(localStorage.getItem(sessionKey) || "null");
      if (
        Array.isArray(q?.songs) &&
        Number.isInteger(q.index) &&
        q.index >= 0 &&
        q.index < q.songs.length &&
        q.songs.every(
          (s) =>
            s?.id && typeof s.name === "string" && Array.isArray(s.artists),
        )
      )
        return q;
    } catch {}
    return null;
  });
  const [queue, setQueue] = state(restored?.songs || []),
    [idx, index] = state(restored?.index || 0),
    [playing, play] = state(false),
    [busy, loading] = state(false),
    [stage, setStage] = state("Connecting"),
    pendingPlay = ref(null),
    [failedTrack, setFailedTrack] = state(null),
    clock = ref(null),
    [duration, length] = state(0),
    [shuffle, mix] = state(false),
    [repeat, loop] = state(0);
  const [moments, storeMoments] = saved("moments:" + (user?.id || "guest"), []);
  const [section, mark] = state(null),
    jump = ref(null);
  const [panel, show] = state(""),
    [menu, options] = state(null),
    [notice, say] = state(""),
    [prefs, setPrefs] = saved("sound-v1", {
      rate: 1,
      vinyl: false,
      eq: [0, 0, 0, 0, 0],
      still: false,
      color: "",
      size: 100,
    }),
    [island, setIsland] = saved("island-on-minimize", true),
    [mini, compact] = state(false),
    [deadline, sleep] = state(0),
    [undo, rememberQueue] = state(null),
    [stopAfter, setStopAfter] = state(false),
    [filter, filterBy] = state(""),
    [order, sort] = state("Default"),
    [history, historySet] = saved("search-" + (user?.id || "guest"), []);
  const partyControl = ref(null);
  const audio = ref(),
    serial = ref(0),
    retried = ref(false),
    main = ref(),
    timer = ref(),
    search = ref();
  const track = queue[idx] || home.songs[0],
    featured = home.artists[slide],
    [kind, id] = page.split("/"),
    playlist = lists?.find((x) => x.id === id);
  const offline = useOffline(user?.id || "guest"),
    files = ref(),
    objectURL = ref();
  effect(
    () => () => {
      if (objectURL.current) URL.revokeObjectURL(objectURL.current);
    },
    [],
  );
  effect(() => {
    try {
      if (!prefs.restore || !queue.length) localStorage.removeItem(sessionKey);
      else {
        const from = Math.max(0, idx - 50);
        localStorage.setItem(
          sessionKey,
          JSON.stringify({
            songs: queue.slice(from, idx + 151),
            index: idx - from,
          }),
        );
      }
    } catch {
      toast("Unable to save this queue");
    }
  }, [queue, idx, prefs.restore]);
  const [discord, connect] = saved("discord:" + (user?.id || "guest"), "");
  effect(() => {
    if (!window.desktop || !discord || !playing || track?.local) return;
    const send = (body) =>
      fetch("/api/presence", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
    let alive = true;
    send({
      client: discord,
      title: track.name,
      artist: track.artists[0]?.name || "",
    })
      .then((r) => {
        if (!r.ok) throw Error();
      })
      .catch(() => {
        if (alive)
          toast(
            "Discord unavailable. Check your application ID and desktop client.",
          );
      });
    return () => {
      alive = false;
      send({}).catch(() => {});
    };
  }, [discord, playing, track?.id]);
  const score = useScore(track, duration, panel === "Lyrics");
  useSound(audio, prefs);
  effect(() => {
    const send = () =>
      window.desktop?.updateIsland?.({
        enabled: island,
        title: track?.name,
        artist: track?.artists?.map((a) => a.name).join(", "),
        img: track?.img,
        playing,
        busy,
        time: audio.current?.currentTime || 0,
        duration,
        vol,
      });
    send();
    // Send playback ticks only while the native floating window is open.
    const refresh = () => {
      if (island && window.desktop?.islandVisible?.()) send();
    };
    const player = audio.current;
    player.addEventListener("timeupdate", refresh);
    window.addEventListener("island-ready", refresh);
    return () => {
      player.removeEventListener("timeupdate", refresh);
      window.removeEventListener("island-ready", refresh);
    };
  }, [island, track, playing, busy, duration, vol]);
  effect(
    () =>
      window.desktop?.onIsland?.((action, value) => {
        if (action === "seek") return seek(value * duration);
        if (action === "louder" || action === "quieter")
          return volume((old) =>
            Math.min(
              1,
              Math.max(
                0,
                Math.round((old + (action === "louder" ? 0.05 : -0.05)) * 100) /
                  100,
              ),
            ),
          );
        if (action === "toggle") toggle();
        else skip(action === "next" ? 1 : -1);
      }),
    [
      track,
      queue,
      idx,
      playing,
      busy,
      shuffle,
      home.songs,
      offline.tracks,
      duration,
    ],
  );
  effect(() => {
    if (!deadline) return;
    const id = setTimeout(() => {
      audio.current.pause();
      sleep(0);
      toast("Sleep timer finished");
    }, deadline - Date.now());
    return () => clearTimeout(id);
  }, [deadline]);
  effect(() => {
    filterBy("");
    sort("Default");
    if (kind === "search" && id) {
      const q = decodeRoute(id);
      historySet((old) => [q, ...old.filter((x) => x !== q)].slice(0, 12));
    }
  }, [page]);
  effect(() => {
    if (!navigator.mediaSession || !track) return;
    navigator.mediaSession.metadata = new MediaMetadata({
      title: track.name,
      artist: track.artists.map((x) => x.name).join(", "),
      album: track.album?.name || "",
    });
    for (const [name, fn] of Object.entries({
      nexttrack: () => skip(1),
      previoustrack: () => skip(-1),
      play: () => !playing && toggle(),
      pause: () => playing && toggle(),
      seekto: (d) => seek(d.seekTime),
    }))
      navigator.mediaSession.setActionHandler(name, fn);
  }, [track, queue, idx, playing, shuffle, duration, busy]);
  function saveMoment() {
    if (!duration || !track) return;
    const at = audio.current.currentTime;
    if (
      moments.some((x) => x.track.id === track.id && Math.abs(x.at - at) < 1)
    ) {
      toast("Already bookmarked");
      return;
    }
    const position =
      at + (Number(localStorage.getItem("offset:" + track.id)) || 0);
    const line = score.lyrics?.plain
      ? null
      : score.lyrics?.lines?.findLast((l) => l.at <= position)?.text;
    storeMoments(
      [
        { track, at, line: line?.slice(0, 160), key: crypto.randomUUID() },
        ...moments,
      ].slice(0, 200),
    );
    toast("Saved at " + fmt(at) + " · Saved moments");
  }
  function partyRequest(action, value) {
    return partyControl.current?.request(action, value);
  }
  function volume(value) {
    const n = typeof value === "function" ? value(audio.current.volume) : value;
    if (!partyRequest("volume", n)) setVolume(n);
  }
  function cancelPreparation() {
    pendingPlay.current?.controller.abort();
    pendingPlay.current = null;
  }
  function resetPlayback() {
    cancelPreparation();
    serial.current++;
    jump.current = null;
    const a = audio.current;
    a.pause();
    a.removeAttribute("src");
    a.load();
    loading(false);
    play(false);
    mark(null);
    sleep(0);
  }
  function markLoop() {
    if (partyControl.current && !partyControl.current.leader)
      return toast("The leader controls looping");
    setStopAfter(false);
    const pos = audio.current.currentTime;
    if (!duration) return;
    if (!section) {
      mark({ from: pos });
      toast("Start set · Choose the end of the loop");
    } else if (section.to) mark(null);
    else if (Math.abs(section.from - pos) < 0.5) {
      mark(null);
      toast("Loop cleared");
    } else {
      const from = Math.min(section.from, pos);
      mark({ from, to: Math.max(section.from, pos) });
      seek(from);
    }
  }
  effect(() => {
    if (!section?.to || !playing) return;
    const a = audio.current;
    const watch = () => {
      if (a.currentTime >= section.to) a.currentTime = section.from;
    };
    const timer = setInterval(watch, 50);
    return () => clearInterval(timer);
  }, [section, playing]);
  async function overlay(on) {
    await window.desktop.mini(on);
    compact(on);
    show(on ? "Lyrics" : "");
    setMobile(false);
  }
  async function radio(t) {
    options(null);
    toast("Building radio…");
    try {
      const tracks = await get("radio/" + t.id);
      const q = [t, ...tracks.filter((x) => x.id !== t.id)];
      if (q.length < 2) throw Error();
      start(q);
      show("Queue");
    } catch {
      toast("Radio unavailable for this track");
    }
  }
  const currentQueue = queue.length ? queue : home.songs;
  function changeQueue(songs, position = idx) {
    if (partyControl.current && !partyControl.current.leader)
      return toast("The leader manages the queue");
    rememberQueue({
      songs: currentQueue,
      position: idx,
      after: songs,
      shuffle,
    });
    setQueue(songs);
    index(position);
  }
  function queuePanel() {
    const clean = uniqueQueue(currentQueue, idx);
    const upcoming = currentQueue.length - idx - 1;
    const transferable = currentQueue.filter((t) => !t.local);
    return (
      <>
        <p className="queueHint">
          {currentQueue.length} tracks · {Math.max(0, upcoming)} up next
        </p>
        <div className="queueActions">
          <B
            i={Shuffle}
            disabled={upcoming < 2}
            onClick={() => {
              mix(false);
              changeQueue([
                ...currentQueue.slice(0, idx + 1),
                ...shuffled(currentQueue.slice(idx + 1)),
              ]);
            }}
          >
            Shuffle upcoming
          </B>
          <B
            i={ListPlus}
            disabled={!transferable.length}
            onClick={() => create({ songs: transferable })}
          >
            Save as playlist
          </B>
          <B
            i={Timer}
            disabled={!track}
            aria-pressed={stopAfter}
            onClick={() => {
              setStopAfter(!stopAfter);
              if (!stopAfter) mark(null);
            }}
          >
            Stop after song
          </B>
          {clean.songs.length < currentQueue.length && (
            <B
              i={CopyMinus}
              onClick={() => changeQueue(clean.songs, clean.index)}
            >
              Remove duplicates
            </B>
          )}
          <B
            i={Trash2}
            disabled={currentQueue.length < 2}
            onClick={() => changeQueue([track], 0)}
          >
            Clear other tracks
          </B>
          {undo && undo.after === queue && (
            <B
              i={Undo2}
              onClick={() => {
                setQueue(undo.songs);
                index(undo.position);
                mix(undo.shuffle);
                rememberQueue(null);
              }}
            >
              Undo
            </B>
          )}
        </div>
        {transferable.length < currentQueue.length && (
          <p className="queueHint">
            Local files stay on this device and are excluded from saved
            playlists.
          </p>
        )}
        {rows(currentQueue, true)}
      </>
    );
  }
  function move(i, to) {
    let a = [...(queue.length ? queue : home.songs)];
    const [item] = a.splice(i, 1);
    if (to >= 0) a.splice(to, 0, item);
    let next = idx;
    if (i === idx) next = to;
    else if (i < idx && (to < 0 || to >= idx)) next--;
    else if (i > idx && to >= 0 && to <= idx) next++;
    changeQueue(a, next);
  }
  function toast(s) {
    say(s);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => say(""), 4200);
  }
  function go(p) {
    location.hash = p;
    setPage(p);
    show("");
    options(null);
    setMobile(false);
    setQ(p.startsWith("search/") ? decodeRoute(p.slice(7)) : "");
  }
  function artist(a) {
    if (a.name === "On this device") {
      go("On this device");
      return;
    }
    go(a.id ? "artist/" + a.id : "search/" + encodeURIComponent(a.name));
  }
  effect(() => {
    const change = () => {
      const p = location.hash.slice(1) || "Home";
      go(p.startsWith("search/") ? p : p.replaceAll("%20", " "));
    };
    window.addEventListener("hashchange", change);
    get("home")
      .then((d) => {
        if (!d.songs.length || !d.artists.length) throw Error();
        setHome(d);
        setSlide((i) => (i < d.artists.length ? i : 0));
        try {
          localStorage.setItem("home-v1", JSON.stringify(d));
        } catch {}
        if (!lists)
          edit(
            (prev) =>
              prev ??
              ["Late Night Drive", "Slow Mornings", "In Rotation"].map(
                (name, i) => ({
                  name,
                  id: String(i),
                  songs: [
                    [0, 4, 10, 7],
                    [2, 3, 8, 9],
                    [5, 1, 6, 11],
                  ][i]
                    .map((j) => d.songs[j])
                    .filter(Boolean),
                }),
              ),
          );
      })
      .catch(
        () =>
          !home.songs.length &&
          fail(
            "Could not load YouTube Music. Check your connection and reload.",
          ),
      );
    return () => window.removeEventListener("hashchange", change);
  }, []);
  effect(() => {
    let active = true;
    expand(false);
    main.current.scrollTop = 0;
    setResult(null);
    fail("");
    let path =
      kind === "search"
        ? "search?q=" + id
        : ["artist", "album"].includes(kind)
          ? "detail/" + page
          : null;
    if (path)
      get(path)
        .then((d) => {
          if (!active) return;
          if (!Array.isArray(d?.songs)) throw Error("Invalid catalog response");
          setResult({
            page,
            data: {
              ...d,
              artists: Array.isArray(d.artists) ? d.artists : [],
              albums: Array.isArray(d.albums) ? d.albums : [],
            },
          });
        })
        .catch(
          () =>
            active && fail("This page is unavailable. Try searching again."),
        );
    return () => (active = false);
  }, [page]);
  effect(() => {
    audio.current.volume = vol;
  }, [vol]);
  const shuffledNext = ref(null);
  effect(() => {
    shuffledNext.current = null;
    if (!shuffle || queue.length < 2) return;
    shuffledNext.current = {
      queue, idx,
      index: (idx + 1 + Math.floor(Math.random() * (queue.length - 1))) % queue.length,
    };
  }, [queue, idx, shuffle]);
  effect(() => {
    if (partyControl.current && !partyControl.current.leader) return;
    if (!playing || repeat === 2) return;
    const next = queue[shuffledNext.current?.index ?? idx + 1] || (repeat ? queue[0] : null);
    if (!has(offline.tracks, next)) warm(next, true);
  }, [playing, idx, queue, shuffle, repeat]);
  // Stage a short opening for the first visible choices, not an entire list.
  const choices = data?.songs || playlist?.songs ||
    (page === "Liked Songs" ? likes : page === "Recently Played" ? recent : home.songs);
  const candidate = page === "Home" && queue.length ? track : choices[0];
  const second = candidate?.id === choices[0]?.id ? choices[1] : choices[0];
  effect(() => {
    if (busy || failedTrack || partyControl.current) return;
    let active = true;
    const retries = [];
    async function stageOpening(song, attempts = 0) {
      if (!song || song.local || document.hidden || has(offline.tracks, song) ||
          partyControl.current || (playing && song.id === track?.id)) return;
      if (!(await warm(song, false, true)) && active && attempts < 3)
        retries.push(setTimeout(() => stageOpening(song, attempts + 1), 2000));
    }
    const first = setTimeout(() => stageOpening(candidate), 30);
    const later = setTimeout(() => stageOpening(second), 450);
    return () => {
      active = false;
      retries.forEach(clearTimeout);
      clearTimeout(first);
      clearTimeout(later);
    };
  }, [candidate?.id, second?.id, busy, playing, failedTrack, track?.id]);
  effect(() => {
    const list = main.current;
    if (!list || busy) return;
    let timer;
    function onScroll(event) {
      const scroller = event.target;
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (document.hidden || partyControl.current || !scroller.isConnected) return;
        const bounds = scroller.getBoundingClientRect();
        const top = bounds.top + (scroller === list ? 60 : 0);
        for (const item of scroller.querySelectorAll("[data-warm-id]")) {
          const box = item.getBoundingClientRect();
          if (box.top < top || box.top >= bounds.bottom ||
              box.left < bounds.left || box.left >= bounds.right) continue;
          const t = { id: item.dataset.warmId };
          if (!has(offline.tracks, t)) warm(t, false, true);
          break;
        }
      }, 320);
    }
    list.addEventListener("scroll", onScroll, true);
    return () => {
      clearTimeout(timer);
      list.removeEventListener("scroll", onScroll, true);
    };
  }, [busy, page, offline.tracks]);
  effect(() => () => cancelPreparation(), []);

  // The initial play promise has its own deadline. Once it resolves, a
  // stalled media element can stay in "waiting" without rejecting anything.
  effect(() => {
    const a = audio.current;
    if (!track || busy || !playing || track.local || partyControl.current) return;
    const seq = serial.current;
    let stall;
    const clear = () => clearTimeout(stall);
    function recover() {
      clear();
      if (seq !== serial.current || partyControl.current || a.ended ||
          (a.paused && !a.error) || !a.getAttribute("src")) return;
      if (!retried.current) {
        start(queue, idx, false, a.currentTime, false, true);
      } else {
        resetPlayback();
        setFailedTrack(track.id);
        toast("Playback stalled. Press Play to retry.");
      }
    }
    function waiting() {
      clear();
      const position = a.currentTime;
      stall = setTimeout(() => {
        if (a.currentTime === position && a.readyState < 3) recover();
      }, 12000);
    }
    a.addEventListener("waiting", waiting);
    a.addEventListener("playing", clear);
    a.addEventListener("error", recover);
    if (a.error) recover();
    else if (a.readyState < 3) waiting();
    return () => {
      clear();
      a.removeEventListener("waiting", waiting);
      a.removeEventListener("playing", clear);
      a.removeEventListener("error", recover);
    };
  }, [busy, playing, track, queue, idx]);
  async function start(q, n = 0, auto = false, from = 0, following = false, retry = false) {
    if (!following && partyControl.current) {
      if (q[n]?.local) return toast("Leave the party to play local tracks");
      if (partyRequest("track", q[n])) return;
    }
    if (!q[n]) {
      toast("No available songs");
      return;
    }
    if (!retry && !following && pendingPlay.current?.id === q[n]?.id) return;
    cancelPreparation();
    const controller = new AbortController();
    pendingPlay.current = { id: q[n].id, controller };
    setStage(has(offline.tracks, q[n]) ? "Opening file" : "Connecting");
    retried.current = retry;
    if (!retry) setStopAfter(false);
    rememberQueue(null);
    const seq = ++serial.current,
      a = audio.current,
      t = q[n];
    mark(null);
    jump.current = from;
    a.pause();
    if (t.local || has(offline.tracks, t)) {
      a.removeAttribute("src");
      a.load();
    }
    if (objectURL.current) {
      URL.revokeObjectURL(objectURL.current);
      objectURL.current = null;
    }
    clock.current?.(0);
    length(0);
    loading(true);

    play(false);
    setQueue(q);
    index(n);
    setFailedTrack(null);
    let failure;
    const deadline = setTimeout(() => {
      if (seq !== serial.current) return;
      cancelPreparation();
      serial.current++;
      a.pause();
      a.removeAttribute("src");
      a.load();
      loading(false);
      play(false);
      if (auto && n + 1 < q.length) {
        toast("Track timed out. Playing the next song.");
        start(q, n + 1, true);
      } else {
        setFailedTrack(t.id);
        toast("Audio timed out. Press Play to retry.");
      }
    }, 32000);
    try {
      if (has(offline.tracks, t)) {
        const blob = await offline.blob(t.id);
        if (seq !== serial.current) return;
        if (!blob) throw Error();
        objectURL.current = URL.createObjectURL(blob);
        a.src = objectURL.current;
      } else {
        if (t.local) throw Error();
        a.removeAttribute("src");
        a.load();
        const result = await get("prepare/" + encodeURIComponent(t.id), controller.signal);
        if (seq !== serial.current) return;
        failure = result.failure;
        if (failure) throw Error(failure);
        a.src = "/api/audio/" + t.id;
      }
      setStage("Starting playback");
      // A guest may still be buffering when the leader pauses or changes tracks.
      if (following) {
        const current = following();
        if (!current || current.id !== t.id) return;
        jump.current = current.position;
        if (!current.playing) {
          a.preload = "auto";
          a.load();
          return;
        }
      }
      await a.play();
    } catch {
      if (seq === serial.current) {
        if (
          auto &&
          !["limited", "denied"].includes(failure) &&
          n + 1 < q.length
        ) {
          toast("Track unavailable. Playing the next song.");
          start(q, n + 1, true);
        } else {
          setFailedTrack(t.id);
          const messages = {
            denied:
              "YouTube declined this stream. Open YouTube Music or use a local file.",
            limited: "YouTube is limiting requests. Try again later.",
            timeout: "The audio server timed out. Press Play to retry.",
            resolver: "YouTube did not provide a playable stream.",
            invalid: "This track has an invalid ID.",
            download:
              "The audio download failed. Check your connection or use a local file.",
          };
          toast(
            messages[failure] ||
              "Audio unavailable. Check your connection or choose a local file.",
          );
        }
      }
    } finally {
      clearTimeout(deadline);
      if (pendingPlay.current?.controller === controller) pendingPlay.current = null;
      if (seq === serial.current) loading(false);
    }
  }
  function toggle() {
    if (partyRequest(playing ? "pause" : "play")) return;
    const a = audio.current;
    if (busy) {
      jump.current = null;
      cancelPreparation();
      serial.current++;
      a.pause();
      a.removeAttribute("src");
      a.load();
      loading(false);
      return;
    }
    if (playing) a.pause();
    else if (a.getAttribute("src") && !a.error)
      a.play().catch(() => toast("Press play again"));
    else start(queue.length ? queue : home.songs, idx);
  }
  function skip(d, auto = false) {
    if (partyRequest("skip", d)) return;
    const q = queue.length ? queue : home.songs;
    if (!q.length) return;
    if (auto && repeat === 2) {
      seek(0);
      audio.current.play();
      return;
    }
    let n = idx + d;
    if (shuffle && d > 0 && q.length > 1) {
      const plan = shuffledNext.current;
      n = plan?.queue === q && plan.idx === idx
        ? plan.index
        : (idx + 1 + Math.floor(Math.random() * (q.length - 1))) % q.length;
    }
    if (auto && n >= q.length && !repeat) {
      if (prefs.autoplay && !track.local) {
        const seq = serial.current;
        get("radio/" + track.id)
          .then((result) => {
            const extra = result.filter((x) => !has(q, x));
            if (extra.length && seq === serial.current && audio.current.ended)
              start([...q, ...extra], q.length, true);
          })
          .catch(() => toast("No more recommendations"));
      }
      return;
    }
    start(q, (n + q.length) % q.length, auto);
  }
  function seek(n) {
    if (partyRequest("seek", +n)) return;
    if (duration) {
      audio.current.currentTime = +n;
      clock.current?.(+n);
    }
  }
  effect(() => {
    const key = (e) => {
      if (e.target.closest("input,textarea,select") && e.key !== "Escape")
        return;
      if (mini && e.key === "Escape") {
        overlay(false);
        return;
      }
      if (e.key === "Escape") {
        importOpen(false);
        create(null);
        options(null);
        show("");
        setMobile(false);
      }
      if (e.target.tagName === "INPUT" || creating || importing) return;
      if (e.ctrlKey || e.altKey || e.metaKey || mini) return;
      if (e.key === "b" && !(prefs.keys || "").includes("b")) {
        saveMoment();
        return;
      }
      if (e.key === "r" && !(prefs.keys || "").includes("r")) {
        markLoop();
        return;
      }
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        e.preventDefault();
        const d = e.key === "ArrowRight" ? 1 : -1;
        e.shiftKey
          ? skip(d)
          : seek(
              Math.min(
                duration,
                Math.max(0, audio.current.currentTime + d * 5),
              ),
            );
      }
      if (e.key.toLowerCase() === (prefs.keys || "lqm")[0])
        show(panel === "Lyrics" ? "" : "Lyrics");
      if (e.key.toLowerCase() === (prefs.keys || "lqm")[1])
        show(panel === "Queue" ? "" : "Queue");
      if (e.key.toLowerCase() === (prefs.keys || "lqm")[2])
        volume(vol ? 0 : 0.72);
      if (e.key === " " && e.target.tagName !== "BUTTON") {
        e.preventDefault();
        toggle();
      }
      if (e.key === "/") {
        e.preventDefault();
        search.current.focus();
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  function addList(t) {
    create({ t });
    options(null);
  }
  function finishList(name) {
    const { t, rename, songs } = creating;
    create(null);
    if (!name) return;
    if (rename) {
      edit(lists.map((x) => (x.id === rename.id ? { ...x, name } : x)));
      return;
    }
    const l = {
      id: Date.now().toString(),
      name,
      songs: songs || (t ? [t] : []),
    };
    edit([...(lists || []), l]);
    options(null);
    if (!t) go("list/" + l.id);
    else toast("Added to " + name);
  }
  const heart = (t) =>
    t.local ? null : (
      <B
        i={Heart}
        label={has(likes, t) ? "Unlike" : "Like"}
        active={has(likes, t)}
        onClick={() => like(flip(likes, t))}
      />
    );
  const more = (t) => (
    <B
      label={"Options for " + t.name}
      i={Ellipsis}
      onClick={() => options(t)}
    />
  );
  const names = (t) => (
    <small>
      {t.artists.map((a, i) => (
        <React.Fragment key={i}>
          {i ? ", " : ""}
          <button onClick={() => artist(a)}>{a.name}</button>
        </React.Fragment>
      ))}
    </small>
  );
  function cards(arr, type = "song") {
    return arr.map((t, i) => {
      const current = type === "song" && track?.id === t.id && queue.length > 0;
      const open = () =>
        current
          ? busy ? undefined : toggle()
          : type === "song"
            ? start(arr, i)
            : type === "artist"
              ? artist(t)
              : go("album/" + t.id);
      return (
        <article
          className={type}
          key={t.id + i}
          {...(type === "song" ? anticipate(t) : {})}
          onContextMenu={(e) => {
            if (type === "song") {
              e.preventDefault();
              options(t);
            }
          }}
        >
          <button
            className="art"
            data-playing={!!current && playing}
            onClick={open}
            aria-label={t.name}
          >
            <Cover item={t} />
            {type !== "artist" && (
              <span>
                {current && busy ? (
                  <LoaderCircle />
                ) : current && playing ? (
                  <Pause fill="currentColor" />
                ) : (
                  <Play fill="currentColor" />
                )}
              </span>
            )}
          </button>
          <div className="caption">
            <button className="title" onClick={open}>
              {t.name}
            </button>
            {type === "song" && more(t)}
          </div>
          {type === "song" ? (
            names(t)
          ) : type === "album" ? (
            <small>{t.sub}</small>
          ) : null}
        </article>
      );
    });
  }
  function rows(arr, q = false) {
    if (!arr?.length) return <p>No songs here yet.</p>;
    const render = (i) => {
      const t = arr[i];
      return (
        <div
          className="row"
          {...anticipate(t)}
          key={t.id + i}
          data-active={q ? idx === i : t.id === track?.id && playing}
        >
          <button className="num" onClick={() => start(arr, i)}>
            {playing && track.id === t.id ? <AudioLines /> : i + 1}
          </button>
          <button onClick={() => start(arr, i)}>
            <Cover item={t} />
          </button>
          <div className="info">
            <button className="title" onClick={() => start(arr, i)}>
              {t.name}
            </button>
            {names(t)}
          </div>
          {!q && (
            <button
              className="albumLink"
              onClick={() => t.album?.id && go("album/" + t.album.id)}
            >
              {t.album?.name}
            </button>
          )}
          {heart(t)}
          <small>{t.duration}</small>
          {q ? (
            <>
              <B
                label="Move up"
                i={ArrowUp}
                disabled={!i}
                onClick={() => move(i, i - 1)}
              />
              <B
                label="Move down"
                i={ArrowDown}
                disabled={i === arr.length - 1}
                onClick={() => move(i, i + 1)}
              />
              <B
                label="Remove from queue"
                disabled={idx === i}
                i={X}
                onClick={() => move(i, -1)}
              />
            </>
          ) : (
            more(t)
          )}
        </div>
      );
    };
    return arr.length > 100
      ? <TrackWindow count={arr.length} render={render} />
      : arr.map((_,i)=>render(i));
  }
  const playBtn = (arr) => (
    <button
      className="primary"
      disabled={!arr?.length}
      onClick={() => start(arr)}
    >
      <Play fill="currentColor" /> Play
    </button>
  );
  function collection(arr, type) {
    return arr.length ? (
      <div className="grid">{cards(arr, type)}</div>
    ) : (
      <p>Your saved {type}s will appear here.</p>
    );
  }
  function content() {
    if (page === "Saved moments")
      return (
        <>
          <h1>Saved moments</h1>
          <p>
            Pick up from a favorite word, chorus or solo. Bookmarks stay on this
            device.
          </p>
          {!moments.length && (
            <div className="emptyMoment">
              <Bookmark />
              <h2>Save a moment as you listen</h2>
              <p>Open the player and choose the bookmark icon.</p>
            </div>
          )}
          {moments.map((m) => (
            <div key={m.key} className="row moment" {...anticipate(m.track)}>
              <button onClick={() => start([m.track], 0, false, m.at)}>
                <Cover item={m.track} />
              </button>
              <div className="info">
                <button
                  className="title"
                  onClick={() => start([m.track], 0, false, m.at)}
                >
                  {m.track.name}
                </button>
                <small>
                  {m.track.artists[0]?.name}
                  {m.line ? " · " + m.line : ""}
                </small>
              </div>
              <button
                className="outline"
                onClick={() => start([m.track], 0, false, m.at)}
              >
                <Play />
                {fmt(m.at)}
              </button>
              <B
                i={X}
                label="Delete bookmark"
                onClick={() =>
                  storeMoments(moments.filter((x) => x.key !== m.key))
                }
              />
            </div>
          ))}
        </>
      );
    if (page === "On this device")
      return (
        <>
          <h1>On this device</h1>
          <p>
            These copies stay on this device until you remove them. Only save
            music you have permission to keep.
          </p>
          <input
            hidden
            ref={files}
            type="file"
            accept="audio/*"
            multiple
            onChange={async (e) => {
              try {
                await offline.loadFiles([...e.target.files]);
                toast("Audio added");
              } catch {
                toast("Could not save audio");
              }
              e.target.value = "";
            }}
          />
          <button className="primary" onClick={() => files.current.click()}>
            <FolderOpen /> Add audio files
          </button>
          {rows(offline.tracks)}
        </>
      );
    if (error)
      return (
        <p>
          {error} <button onClick={() => location.reload()}>Reload</button>
        </p>
      );
    if (kind === "Home" && featured)
      return (
        <>
          <div className={"hero slide" + slide} key={slide}>
            <img
              fetchPriority="high"
              src={(featured.img || "/cover.svg").replace(
                /=w\d+-h\d+/,
                "=w1200-h550",
              )}
              onError={(e) => {
                if (e.currentTarget.src !== featured.img)
                  e.currentTarget.src = featured.img;
              }}
            />
            <div className="feature">
              <label>
                <AudioLines /> Artist spotlight
              </label>
              <h1 onClick={() => artist(featured)}>{featured.name}</h1>
              <div className="actions">
                <button
                  className="primary"
                  onClick={async () => {
                    cancelPreparation();
                    setStage("Loading artist");
                    const token = ++serial.current;
                    try {
                      loading(true);
                      let d = await get(
                        "detail/artist/" + featured.id,
                        AbortSignal.timeout(15000),
                      );
                      if (serial.current !== token) return;
                      loading(false);
                      start(d.songs);
                    } catch {
                      if (serial.current !== token) return;
                      loading(false);
                      toast("Artist unavailable");
                    }
                  }}
                >
                  <Play fill="currentColor" />
                  Play
                </button>
                <button className="glass" onClick={() => artist(featured)}>
                  View artist <ArrowUpRight />
                </button>
              </div>
            </div>
            <div className="dots">
              {home.artists.slice(0, 4).map((a, i) => (
                <B
                  key={i}
                  label={"Feature " + a.name}
                  active={i === slide}
                  onClick={() => setSlide(i)}
                />
              ))}
            </div>
          </div>
          <div className="stations">
            <button
              className="radioTile"
              onClick={() => radio(likes[0] || recent[0] || home.songs[0])}
            >
              <span className="dial">
                <Radio />
              </span>
              <span>
                My radio<small>From your favorites</small>
              </span>
            </button>
            {["Daily mix", "On repeat", "Discover more"].map((name, i) => {
              const arr = [
                ...new Map(
                  [...(i === 1 ? recent : likes), ...home.songs, ...recent].map(
                    (x) => [x.id, x],
                  ),
                ).values(),
              ];
              const day = Math.floor(Date.now() / 86400000);
              const seed = arr[(day + i * 3) % arr.length];
              return (
                <button
                  key={name}
                  onClick={() => (i === 1 ? start(arr) : radio(seed))}
                >
                  <Cover item={i === 1 ? arr[0] : seed} />
                  <span>
                    {name}
                    <small>
                      {i === 1
                        ? "Play recent picks"
                        : seed.artists[0]?.name || "Similar artists"}
                    </small>
                  </span>
                </button>
              );
            })}
          </div>
          {queue.length > 0 && queue[idx + 1] && (
            <button className="nextCard" onClick={() => show("Queue")}>
              <CornerDownRight /> Up next <Cover item={queue[idx + 1]} />
              <strong>{queue[idx + 1].name}</strong> ·{" "}
              {queue[idx + 1].artists[0]?.name}
              <ListMusic />
            </button>
          )}
          <Rail title="Quick picks">{cards(home.songs)}</Rail>
          <Rail title="Popular artists">{cards(home.artists, "artist")}</Rail>
          {recent.length > 0 && (
            <Rail title="Recently played">{cards(recent)}</Rail>
          )}
        </>
      );
    if (page === "Discover")
      return (
        <>
          <h1>Discover</h1>
          {!!history.length && (
            <div className="rack mix">
              {history.map((h) => (
                <button
                  key={h}
                  onClick={() => go("search/" + encodeURIComponent(h))}
                >
                  {h}
                </button>
              ))}
              <button onClick={() => historySet([])}>Clear searches</button>
            </div>
          )}
          <div className="genres">
            {[
              "Pop",
              "Hip-Hop",
              "Indie",
              "Electronic",
              "R&B",
              "Jazz",
              "Rock",
              "Soul",
              "Country",
              "Classical",
              "K-Pop",
              "Latin",
            ].map((x, i) => (
              <button
                key={x}
                style={{ "--h": (i * 53 + 340) % 360 }}
                onClick={() => go("search/" + encodeURIComponent(x + " hits"))}
              >
                {x}
                <Disc3 />
              </button>
            ))}
          </div>
        </>
      );
    if (page === "Artists" || page === "Albums")
      return (
        <>
          <h1>{page}</h1>
          {page === "Artists"
            ? collection(following, "artist")
            : collection(albums, "album")}
        </>
      );
    if (
      kind === "list" ||
      page === "Liked Songs" ||
      page === "Recently Played"
    ) {
      let arr = (
        playlist?.songs || (page === "Liked Songs" ? likes : recent)
      ).filter((t) =>
        [t.name, ...t.artists.map((x) => x.name)]
          .join(" ")
          .toLowerCase()
          .includes(filter.toLowerCase()),
      );
      if (order === "Title") arr.sort((a, b) => a.name.localeCompare(b.name));
      if (order === "Artist")
        arr.sort((a, b) =>
          (a.artists[0]?.name || "").localeCompare(b.artists[0]?.name || ""),
        );
      if (order === "Reverse") arr.reverse();
      return (
        <>
          <h1>{playlist?.name || decodeRoute(page)}</h1>
          <div className="actions playlistTools">
            {playBtn(arr)}
            <B
              className="listTool"
              i={Shuffle}
              disabled={arr.length < 2}
              onClick={() => {
                mix(false);
                start(shuffled(arr));
              }}
            >
              Shuffle play
            </B>
            <B
              className="listTool"
              i={ListPlus}
              disabled={!arr.length}
              onClick={() => {
                const base = queue.length ? queue : track ? [track] : [];
                changeQueue([...base, ...arr], base.length ? idx : 0);
                toast("Added " + arr.length + " to queue");
              }}
            >
              Queue all
            </B>
            {playlist && (
              <B
                className="listTool"
                i={Copy}
                onClick={() => create({ songs: [...playlist.songs] })}
              >
                Duplicate
              </B>
            )}
            {playlist && (
              <B
                label="Delete playlist"
                i={Trash2}
                onClick={() => {
                  if (confirm("Delete playlist?")) {
                    edit(without(lists, playlist));
                    go("Home");
                  }
                }}
              />
            )}
          </div>
          <div className="rack mix">
            <input
              aria-label="Filter tracks"
              placeholder="Find in this list"
              value={filter}
              onChange={(e) => filterBy(e.target.value)}
            />
            <select
              aria-label="Sort tracks"
              value={order}
              onChange={(e) => sort(e.target.value)}
            >
              {["Default", "Title", "Artist", "Reverse"].map((x) => (
                <option key={x}>{x}</option>
              ))}
            </select>
            {playlist && (
              <button
                onClick={() => {
                  create({ rename: playlist });
                }}
              >
                Rename
              </button>
            )}
            {playlist?.songs.length > 0 && (
              <button
                onClick={() => {
                  const songs = playlist.songs
                    .filter((t) => !t.local)
                    .map((t) => ({
                      id: t.id,
                      name: t.name,
                      artist: t.artists[0]?.name || "",
                    }));
                  const file = new Blob(
                    [
                      JSON.stringify({
                        format: "stillwave1",
                        name: playlist.name,
                        songs,
                      }),
                    ],
                    { type: "application/json" },
                  );
                  const a = document.createElement("a");
                  a.href = URL.createObjectURL(file);
                  a.download = "Playlist.stillwave";
                  a.click();
                  setTimeout(() => URL.revokeObjectURL(a.href), 30000);
                }}
              >
                Export to share
              </button>
            )}
          </div>
          {rows(arr)}
        </>
      );
    }
    if (data && kind === "search")
      return (
        <>
          <h1>Results for “{decodeRoute(id)}”</h1>
          {!!data.artists.length && (
            <Rail title="Artists">{cards(data.artists, "artist")}</Rail>
          )}
          <h2>Songs</h2>
          {rows(data.songs)}
          {!!data.albums.length && (
            <Rail title="Albums">{cards(data.albums, "album")}</Rail>
          )}
        </>
      );
    if (data && kind === "artist")
      return (
        <>
          <div className="profile">
            <Cover item={data} />
            <div>
              <label>Artist</label>
              <h1>{data.name}</h1>
              {data.sub && <p>{data.sub} subscribers on YouTube</p>}
              <div className="actions">
                {playBtn(data.songs)}
                <button
                  className="outline"
                  onClick={() =>
                    follow(
                      flip(following, { id, name: data.name, img: data.img }),
                    )
                  }
                >
                  {has(following, data) ? "Following" : "Follow"}
                </button>
              </div>
            </div>
          </div>
          <h2>Popular</h2>
          {rows(expanded ? data.songs : data.songs.slice(0, 5))}
          <button
            className="link"
            onClick={() =>
              data.songs.length > 5
                ? expand(!expanded)
                : go("search/" + encodeURIComponent(data.name))
            }
          >
            {expanded ? "Show less" : "More songs"} <ChevronRight />
          </button>
          {!!data.albums.length && (
            <Rail title="Discography">{cards(data.albums, "album")}</Rail>
          )}
          {!!data.artists.length && (
            <Rail title="Similar artists">{cards(data.artists, "artist")}</Rail>
          )}
          {data.bio && (
            <>
              <h2>About</h2>
              <p>{data.bio}</p>
            </>
          )}
        </>
      );
    if (data && kind === "album")
      return (
        <>
          <div className="profile album">
            <Cover item={data} />
            <div>
              <label>Album · {data.sub}</label>
              <h1>{data.name}</h1>
              {names(data)}
              <div className="actions">
                {playBtn(data.songs)}
                <button
                  className="outline"
                  onClick={() =>
                    save(
                      flip(albums, {
                        id,
                        name: data.name,
                        img: data.img,
                        sub: data.sub,
                      }),
                    )
                  }
                >
                  {has(albums, data) ? "Saved" : "Save album"}
                </button>
              </div>
            </div>
          </div>
          {rows(data.songs)}
        </>
      );
    return <LoaderCircle className="spin" />;
  }
  const drawer = (name, I) => (
    <B
      i={I}
      label={name}
      active={panel === name}
      onClick={() => show(panel === name ? "" : name)}
    />
  );
  return (
    <div
      className={[
        "app",
        dark ? "dark" : "",
        mini ? "mini" : "",
        prefs.still ? "still" : "",
      ].join(" ")}
      style={{ "--red": prefs.color || undefined, "--scale": prefs.size / 100 }}
    >
      {mobile && <div className="veil" onClick={() => setMobile(false)} />}
      <aside className={mobile ? "open" : ""}>
        <button className="brand" onClick={() => go("Home")}>
          <img src="/wave.svg" />
          Stillwave
        </button>
        {nav.map(([p, I], i) => (
          <React.Fragment key={p}>
            {i === 2 && <label>Library</label>}
            <B i={I} active={page === p} onClick={() => go(p)}>
              {p}
            </B>
          </React.Fragment>
        ))}
        <label>
          Playlists
          <B label="Create playlist" i={Plus} onClick={() => addList()} />
        </label>
        <B
          i={Import}
          onClick={() => {
            setMobile(false);
            importOpen(true);
          }}
        >
          Import playlist
        </B>
        {lists?.map((l, i) => (
          <B
            key={l.id}
            active={l === playlist}
            onClick={() => go("list/" + l.id)}
          >
            <span className={"tile c" + (i % 4)}>
              {l.songs[0] ? <Cover item={l.songs[0]} /> : <Music2 />}
            </span>
            <span>{l.name}</span>
          </B>
        ))}
        <div className="spacer" />
        <B
          i={Users}
          onClick={() => {
            setMobile(false);
            show("Friends");
          }}
        >
          Friends
        </B>
        <B
          i={SlidersHorizontal}
          onClick={() => {
            setMobile(false);
            show("Sound & settings");
          }}
        >
          Sound & settings
        </B>
        <B
          i={Settings2}
          onClick={() => {
            setMobile(false);
            show("Settings");
          }}
        >
          Settings
        </B>
      </aside>
      <main ref={main}>
        <div className="top">
          <B
            label="Menu"
            className="mobile"
            i={Menu}
            onClick={() => setMobile(true)}
          />
          <B label="Back" i={ChevronLeft} onClick={() => history.back()} />
          <B
            label="Forward"
            i={ChevronRight}
            onClick={() => history.forward()}
          />
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (query.trim())
                go("search/" + encodeURIComponent(query.trim()));
            }}
          >
            <Search />
            <input
              ref={search}
              onFocus={primeSearch}
              value={query}
              onChange={(e) => {
                primeSearch();
                setQ(e.target.value);
              }}
              placeholder="Search songs, artists, albums"
              maxLength="150"
            />
            {query ? (
              <B label="Clear" type="button" i={X} onClick={() => setQ("")} />
            ) : (
              <kbd>/</kbd>
            )}
          </form>
          <div className="spacer" />
          <B
            label="Toggle theme"
            i={dark ? Sun : Moon}
            onClick={() => theme(!dark)}
          />
          <B
            label={user ? "Profile" : "Sign in"}
            className={user ? "avatar" : "signin"}
            onClick={() => {
              setMobile(false);
              show("Settings");
            }}
          >
            {user ? null : "Sign in"}
          </B>
        </div>
        <Recovery
          key={page}
          home={page === "Home" ? undefined : () => go("Home")}
        >
          <CatalogPage render={content} />
        </Recovery>
      </main>
      {track && (
        <PlayerClock clock={clock}>
          {(time) => (
            <footer>
              <div className="now">
                <button onClick={() => show("Now playing")}>
                  <Cover item={track} />
                </button>
                <div className="info">
                  <button className="title" onClick={() => show("Now playing")}>
                    {track.name}
                  </button>
                  {busy ? (
                    <LoadingStatus key={track.id} stage={stage} />
                  ) : failedTrack === track.id && !track.local ? (
                    <small className="trackRecovery">
                      <button
                        onClick={() =>
                          window.desktop
                            .openTrack(track.id)
                            .catch(() => toast("Could not open YouTube Music"))
                        }
                      >
                        YouTube Music
                      </button>
                      <label>
                        Use file
                        <input
                          hidden
                          type="file"
                          accept="audio/*"
                          onChange={async (e) => {
                            const file = e.target.files[0];
                            if (!file) return;
                            e.target.value = "";
                            const seq = serial.current;
                            try {
                              await offline.save(track, file);
                              if (seq === serial.current) {
                                setFailedTrack(null);
                                toast(
                                  "Saved to this track. Press Play to listen.",
                                );
                              }
                            } catch {
                              toast("Could not save this audio file.");
                            }
                          }}
                        />
                      </label>
                    </small>
                  ) : (
                    names(track)
                  )}
                </div>
                {heart(track)}
                {more(track)}
              </div>
              <div className="transport">
                <div className="controls">
                  <B
                    label="Shuffle"
                    i={Shuffle}
                    active={shuffle}
                    onClick={() => mix(!shuffle)}
                  />
                  <B
                    label="Previous"
                    i={SkipBack}
                    onClick={() => (time > 4 ? seek(0) : skip(-1))}
                  />
                  <B
                    label={
                      busy ? "Cancel loading" : playing ? "Pause" : "Play song"
                    }
                    className="toggle"
                    i={busy ? LoaderCircle : playing ? Pause : Play}
                    onClick={toggle}
                  />
                  <B label="Next" i={SkipForward} onClick={() => skip(1)} />
                  <B
                    label="Repeat"
                    active={!!repeat}
                    i={repeat === 2 ? Repeat1 : Repeat}
                    onClick={() => loop((repeat + 1) % 3)}
                  />
                </div>
                <div className="bar">
                  {fmt(time)}
                  <input
                    type="range"
                    aria-label="Seek"
                    value={time}
                    max={duration || 1}
                    step=".01"
                    onChange={(e) => seek(e.target.value)}
                    style={{ "--pct": (time / (duration || 1)) * 100 + "%" }}
                  />
                  {duration ? fmt(duration) : track.duration || "0:00"}
                </div>
              </div>
              <div className="tools">
                <B
                  label="Bookmark position"
                  className="bookmark"
                  i={
                    moments.some(
                      (x) =>
                        x.track.id === track.id && Math.abs(x.at - time) < 1,
                    )
                      ? BookmarkCheck
                      : Bookmark
                  }
                  disabled={!duration}
                  onClick={saveMoment}
                />
                {drawer("Lyrics", MicVocal)}
                {drawer("Queue", ListMusic)}
                <B
                  i={vol ? Volume2 : VolumeX}
                  label="Mute"
                  onClick={() => volume(vol ? 0 : 0.72)}
                />
                <input
                  aria-label="Volume"
                  type="range"
                  step=".01"
                  max="1"
                  value={vol}
                  onChange={(e) => volume(+e.target.value)}
                  style={{ "--pct": vol * 100 + "%" }}
                />
                {drawer(
                  "Now playing",
                  panel === "Now playing" ? Minimize2 : Maximize2,
                )}
              </div>
            </footer>
          )}
        </PlayerClock>
      )}
      {importing && (
        <ImportList
          close={() => importOpen(false)}
          save={(l) => {
            edit((prev) => [...(prev || []), l]);
            importOpen(false);
            go("list/" + l.id);
          }}
        />
      )}
      {creating && (
        <NewList
          initial={creating.rename?.name}
          close={() => create(null)}
          save={finishList}
        />
      )}
      <audio
        ref={audio}
        onPlaying={() => {
          play(true);
          if (!track.local)
            remember([track, ...without(recent, track)].slice(0, 80));
        }}
        onPause={() => play(false)}
        onLoadedMetadata={(e) => {
          if (jump.current) {
            e.target.currentTime = jump.current;
            jump.current = null;
          }
        }}
        onTimeUpdate={(e) => clock.current?.(e.target.currentTime)}
        onDurationChange={(e) => {
          if (Number.isFinite(e.target.duration)) length(e.target.duration);
        }}
        onEnded={() => {
          if (partyControl.current && !partyControl.current.leader) return;
          if (stopAfter) {
            setStopAfter(false);
            mark(null);
            play(false);
            return;
          }
          if (section?.to) {
            seek(section.from);
            audio.current.play();
          } else skip(1, true);
        }}
      />
      <section className={panel === "Friends" ? "panel" : "socialDock"}>
        {panel === "Friends" && (
          <header>
            <h2>Friends</h2>
            <B label="Close" i={X} onClick={() => show("")} />
          </header>
        )}
        <Social
          control={partyControl}
          skip={skip}
          seek={seek}
          reset={resetPlayback}
          setVolume={setVolume}
          volume={vol}
          adjust={volume}
          rate={prefs.rate}
          settings={() => show("Settings")}
          visible={panel === "Friends"}
          user={user}
          audio={audio}
          start={start}
          track={track}
          busy={busy}
          toast={toast}
          open={() => show("Friends")}
        />
      </section>
      {panel && panel !== "Friends" && (
        <div
          className={
            "panel " +
            (["Lyrics", "Now playing"].includes(panel) ? "immersive" : "")
          }
        >
          {track && ["Lyrics", "Now playing"].includes(panel) && (
            <div className="wash">
              <Cover item={track} />
            </div>
          )}
          <header>
            <h2>{panel}</h2>
            {window.desktop && ["Lyrics", "Now playing"].includes(panel) && (
              <B
                label="Mini player"
                i={PictureInPicture2}
                onClick={() => overlay(true)}
              />
            )}
            <B label="Close" i={X} onClick={() => show("")} />
          </header>
          {panel === "Sound & settings" ? (
            <Studio
              discord={discord}
              connect={connect}
              audio={audio}
              prefs={prefs}
              set={setPrefs}
              track={track}
              toast={toast}
              sleep={sleep}
              deadline={deadline}
            />
          ) : panel === "Settings" ? (
            <>
              {window.desktop?.updateIsland && (
                <button
                  type="button"
                  className="islandPref"
                  role="switch"
                  aria-checked={island}
                  onClick={() => setIsland(!island)}
                >
                  <span>
                    <strong>Floating player on minimize</strong>
                    <small>
                      Drag the title to move. Click the artwork to restore
                      Stillwave or scroll over it to change volume.
                    </small>
                  </span>
                  <i />
                </button>
              )}
              <Account user={user} status={status} copyGuest={copyGuest} />
              <p>
                {likes.length} liked songs · {following.length} followed artists
              </p>
              <button className="outline" onClick={() => theme(!dark)}>
                {dark ? "Light" : "Dark"} appearance
              </button>
              <p>
                Music from YouTube Music. Lyrics from AMLL and LRCLIB with local
                word alignment.
              </p>
            </>
          ) : panel === "Queue" ? (
            queuePanel()
          ) : (
            track && (
              <div className="stage">
                <div>
                  <Cover item={track} />
                  <h2>{track.name}</h2>
                  {names(track)}
                  <div className="actions">
                    <button className="primary" onClick={toggle}>
                      {busy ? "Cancel" : playing ? "Pause" : "Play"}
                    </button>
                    {drawer("Lyrics", MicVocal)}
                    {heart(track)}
                    <B
                      i={Bookmark}
                      disabled={!duration}
                      label="Save this moment"
                      onClick={saveMoment}
                    />
                    <B
                      i={Repeat2}
                      disabled={!duration}
                      active={!!section}
                      label={
                        section?.to
                          ? "Clear loop"
                          : section
                            ? "Set loop end"
                            : "Set loop start"
                      }
                      onClick={markLoop}
                    />
                  </div>
                  {section && (
                    <button className="loopRange" onClick={() => mark(null)}>
                      A {fmt(section.from)} · B{" "}
                      {section.to ? fmt(section.to) : "…"}　×
                    </button>
                  )}
                </div>
                {panel === "Lyrics" && (
                  <Lyrics
                    key={track.id}
                    id={track.id}
                    audio={audio}
                    score={score}
                    toast={toast}
                    reducedMotion={prefs.still}
                    duration={duration}
                    seek={seek}
                  />
                )}
              </div>
            )
          )}
        </div>
      )}
      {menu && (
        <div className="veil" onClick={() => options(null)}>
          <div className="dialog" onClick={(e) => e.stopPropagation()}>
            <header>
              <h3>{menu.name}</h3>
              <B i={X} label="Dismiss" onClick={() => options(null)} />
            </header>
            <B
              i={Download}
              onClick={async () => {
                const t = menu;
                options(null);
                try {
                  if (has(offline.tracks, t)) {
                    if (!confirm("Remove this offline copy?")) return;
                    await offline.save(t, null);
                    toast("Removed offline copy");
                  } else {
                    toast("Saving audio…");
                    await offline.download(t);
                    toast("Saved on this device");
                  }
                } catch {
                  toast("Could not update offline library");
                }
              }}
            >
              {has(offline.tracks, menu)
                ? "Remove offline copy"
                : "Save offline"}
            </B>
            <B
              i={ListPlus}
              onClick={() => {
                changeQueue([...currentQueue, menu]);
                options(null);
                toast("Added to queue");
              }}
            >
              Add to queue
            </B>
            <B
              i={PlaySquare}
              onClick={() => {
                const a = [...(queue.length ? queue : home.songs)];
                a.splice(idx + 1, 0, menu);
                changeQueue(a);
                options(null);
                toast("Playing next");
              }}
            >
              Play next
            </B>
            {!menu.local && (
              <>
                <B i={Radio} onClick={() => radio(menu)}>
                  Start radio
                </B>
                <B
                  i={Link2}
                  onClick={async () => {
                    try {
                      await navigator.clipboard.writeText(
                        "https://music.youtube.com/watch?v=" + menu.id,
                      );
                      options(null);
                      toast("Link copied");
                    } catch {
                      toast("Clipboard unavailable");
                    }
                  }}
                >
                  Copy song link
                </B>
                {menu.album?.id && (
                  <B i={Disc3} onClick={() => go("album/" + menu.album.id)}>
                    View album
                  </B>
                )}
                <B
                  i={Heart}
                  onClick={() => {
                    like(flip(likes, menu));
                    options(null);
                  }}
                >
                  {has(likes, menu) ? "Remove from liked songs" : "Like song"}
                </B>
                <label>Playlists</label>
                {lists?.map((l) => (
                  <B
                    key={l.id}
                    i={has(l.songs, menu) ? Check : Plus}
                    onClick={() => {
                      edit(
                        lists.map((x) =>
                          x === l ? { ...l, songs: flip(l.songs, menu) } : x,
                        ),
                      );
                      options(null);
                      toast(
                        has(l.songs, menu)
                          ? "Removed from " + l.name
                          : "Added to " + l.name,
                      );
                    }}
                  >
                    {l.name}
                  </B>
                ))}
                <B i={Plus} onClick={() => addList(menu)}>
                  New playlist
                </B>
              </>
            )}
          </div>
        </div>
      )}
      {mini && (
        <div className="miniBar">
          <strong>{track?.name}</strong>
          <B label="Previous track" i={SkipBack} onClick={() => skip(-1)} />
          <B
            label="Toggle playback"
            i={playing ? Pause : Play}
            onClick={toggle}
          />
          <B label="Next track" i={SkipForward} onClick={() => skip(1)} />
          <B
            label="Restore player"
            i={Maximize2}
            onClick={() => overlay(false)}
          />
        </div>
      )}
      {notice && <div className="toast">{notice}</div>}
    </div>
  );
}
createRoot(document.getElementById("root")).render(
  <Recovery>
    <Root App={App} />
  </Recovery>,
);
