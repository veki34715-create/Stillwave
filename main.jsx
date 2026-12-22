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

const get = async (path) => {
  let r = await fetch("/api/" + path);
  if (!r.ok) throw Error("Unavailable");
  return r.json();
};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const warm = (t, buffer = false) => {
  if (t?.id)
    fetch("/api/" + (buffer ? "next/" : "warm/") + t.id).catch(() => {});
};
let intent;
function anticipate(t) {
  return {
    onMouseEnter: () => {
      clearTimeout(intent);
      intent = setTimeout(() => warm(t), 170);
    },
    onMouseLeave: () => clearTimeout(intent),
    onFocus: () => warm(t),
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
  ["Albums", Disc3],
  ["Artists", MicVocal],
];
const has = (list, t) => list.some((x) => x.id === t?.id);
const without = (list, t) => list.filter((x) => x.id !== t.id);
const flip = (list, t) => (has(list, t) ? without(list, t) : [t, ...list]);
function saved(key, initial) {
  const [val, set] = state(
    JSON.parse(localStorage.getItem(key) ?? "null") ?? initial,
  );
  effect(() => localStorage.setItem(key, JSON.stringify(val)), [val]);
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
function App({ user }) {
  const { field, status, copyGuest } = useLibrary(user);
  const [importing, importOpen] = state(false),
    [creating, create] = state(null);
  const [expanded, expand] = state(false);
  const [home, setHome] = state({ songs: [], artists: [] }),
    [page, setPage] = state(
      location.hash.startsWith("#search/")
        ? location.hash.slice(1)
        : location.hash.slice(1).replaceAll("%20", " ") || "Home",
    ),
    [data, setData] = state(null),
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
    [vol, volume] = saved("vol", 0.72);
  const [queue, setQueue] = state([]),
    [idx, index] = state(0),
    [playing, play] = state(false),
    [busy, loading] = state(false),
    [time, tick] = state(0),
    [duration, length] = state(0),
    [shuffle, mix] = state(false),
    [repeat, loop] = state(0);
  const [panel, show] = state(""),
    [menu, options] = state(null),
    [notice, say] = state(""),
    [lyrics, setLyrics] = state(null);
  const audio = ref(),
    serial = ref(0),
    main = ref(),
    timer = ref(),
    search = ref();
  const track = queue[idx] || home.songs[0],
    featured = home.artists[slide],
    [kind, id] = page.split("/"),
    playlist = lists?.find((x) => x.id === id);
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
    setQ(p.startsWith("search/") ? decodeURIComponent(p.slice(7)) : "");
  }
  function artist(a) {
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
      .catch(() =>
        fail("Could not load YouTube Music. Check your connection and reload."),
      );
    return () => window.removeEventListener("hashchange", change);
  }, []);
  effect(() => {
    let active = true;
    expand(false);
    main.current.scrollTop = 0;
    setData(null);
    fail("");
    let path =
      kind === "search"
        ? "search?q=" + id
        : ["artist", "album"].includes(kind)
          ? "detail/" + page
          : null;
    if (path)
      get(path)
        .then((d) => active && setData(d))
        .catch(
          () =>
            active && fail("This page is unavailable. Try searching again."),
        );
    return () => (active = false);
  }, [page]);
  effect(() => {
    audio.current.volume = vol;
  }, [vol]);
  const visible =
    data?.songs ||
    playlist?.songs ||
    (page === "Liked Songs"
      ? likes
      : page === "Recently Played"
        ? recent
        : page === "Home"
          ? home.songs
          : null);
  effect(() => {
    if (!visible?.length) return;
    const a = setTimeout(() => {
      warm(visible[0]);
      warm(visible[1]);
    }, 200);
    const c = setTimeout(() => {
      warm(visible[4]);
      warm(visible[5]);
    }, 7800);
    const b = setTimeout(() => {
      warm(visible[2]);
      warm(visible[3]);
    }, 3900);
    return () => {
      clearTimeout(a);
      clearTimeout(b);
      clearTimeout(c);
    };
  }, [visible?.[0]?.id, page]);
  effect(() => {
    if (!playing || shuffle || repeat === 2) return;
    const next = queue[idx + 1] || (repeat ? queue[0] : null);
    const n = setTimeout(() => warm(next, true), 400);
    return () => clearTimeout(n);
  }, [playing, idx, queue, shuffle, repeat]);
  effect(() => {
    if (page !== "Home" || !featured?.id) return;
    const handle = setTimeout(
      () =>
        get("detail/artist/" + featured.id)
          .then((result) => warm(result.songs[0]))
          .catch(() => {}),
      3300,
    );
    return () => clearTimeout(handle);
  }, [page, featured?.id]);
  async function start(q, n = 0, auto = false) {
    if (!q.length) {
      toast("No available songs");
      return;
    }
    const seq = ++serial.current,
      a = audio.current,
      t = q[n];
    a.pause();
    a.removeAttribute("src");
    a.load();
    tick(0);
    length(0);
    loading(true);
    setLyrics(null);
    play(false);
    setQueue(q);
    index(n);
    try {
      a.src = "/api/audio/" + t.id;
      await a.play();
    } catch {
      if (seq === serial.current) {
        if (auto && n + 1 < q.length) {
          toast("Track unavailable. Playing the next song.");
          start(q, n + 1, true);
        } else toast("Couldn’t play this track. Try another song or retry.");
      }
    } finally {
      if (seq === serial.current) loading(false);
    }
  }
  function toggle() {
    const a = audio.current;
    if (busy) {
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
    const q = queue.length ? queue : home.songs;
    if (!q.length) return;
    if (auto && repeat === 2) {
      seek(0);
      audio.current.play();
      return;
    }
    let n = idx + d;
    if (shuffle && d > 0 && q.length > 1)
      n = (idx + 1 + Math.floor(Math.random() * (q.length - 1))) % q.length;
    if (auto && n >= q.length && !repeat) return;
    start(q, (n + q.length) % q.length, auto);
  }
  function seek(n) {
    if (duration) {
      audio.current.currentTime = +n;
      tick(+n);
    }
  }
  effect(() => {
    if (!duration || !track || busy) return;
    let active = true;
    async function load() {
      const p = new URLSearchParams({
        name: track.artists[0]?.name || "",
        title: track.name,
        duration: Math.round(duration),
      });
      try {
        while (active) {
          let d = await get("lyrics/" + track.id + "?" + p);
          if (!active) return;
          setLyrics(d);
          if (!d.pending) return;
          await wait(2200);
        }
      } catch {
        if (active) setLyrics({ lines: [] });
      }
    }
    load();
    return () => (active = false);
  }, [duration, track?.id, busy]);
  effect(() => {
    const key = (e) => {
      if (e.key === "Escape") {
        importOpen(false);
        create(null);
        options(null);
        show("");
        setMobile(false);
      }
      if (e.target.tagName === "INPUT" || creating || importing) return;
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
  effect(() => {
    if (!playing || panel !== "Lyrics") return;
    const timer = setInterval(() => tick(audio.current.currentTime), 40);
    return () => clearInterval(timer);
  }, [playing, panel]);
  const activeLine = lyrics?.lines.findLastIndex((l) => l.at <= time);
  effect(() => {
    if (panel === "Lyrics")
      document
        .querySelector(".current")
        ?.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [activeLine, panel]);
  function addList(t) {
    create({ t });
    options(null);
  }
  function finishList(name) {
    const { t } = creating;
    create(null);
    if (!name) return;
    const l = { id: Date.now().toString(), name, songs: t ? [t] : [] };
    edit([...(lists || []), l]);
    options(null);
    if (!t) go("list/" + l.id);
    else toast("Added to " + name);
  }
  const heart = (t) => (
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
      const open = () =>
        type === "song"
          ? start(arr, i)
          : type === "artist"
            ? artist(t)
            : go("album/" + t.id);
      return (
        <article
          className={type}
          key={t.id + i}
          onContextMenu={(e) => {
            if (type === "song") {
              e.preventDefault();
              options(t);
            }
          }}
        >
          <button
            className="art"
            {...(type === "song" ? anticipate(t) : {})}
            onClick={open}
            aria-label={t.name}
          >
            <Cover item={t} />
            {type !== "artist" && (
              <span>
                <Play fill="currentColor" />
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
    return arr?.length ? (
      arr.map((t, i) => (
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
          {more(t)}
        </div>
      ))
    ) : (
      <p>No songs here yet.</p>
    );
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
            <img src={featured.img.replace(/=w\d+-h\d+/, "=w1500-h625")} />
            <div className="feature">
              <label>
                <AudioLines /> Artist spotlight
              </label>
              <h1 onClick={() => artist(featured)}>{featured.name}</h1>
              <div className="actions">
                <button
                  className="primary"
                  onClick={async () => {
                    const token = ++serial.current;
                    try {
                      loading(true);
                      let d = await get("detail/artist/" + featured.id);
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
      let arr = playlist?.songs || (page === "Liked Songs" ? likes : recent);
      return (
        <>
          <h1>{playlist?.name || decodeURIComponent(page)}</h1>
          <div className="actions">
            {playBtn(arr)}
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
          {rows(arr)}
        </>
      );
    }
    if (data && kind === "search")
      return (
        <>
          <h1>Results for “{decodeURIComponent(id)}”</h1>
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
    <div className={dark ? "app dark" : "app"}>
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
              value={query}
              onChange={(e) => setQ(e.target.value)}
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
        {content()}
      </main>
      {track && (
        <footer>
          <div className="now">
            <button onClick={() => show("Now playing")}>
              <Cover item={track} />
            </button>
            <div className="info">
              <button className="title" onClick={() => show("Now playing")}>
                {track.name}
              </button>
              {busy ? <small>Preparing audio…</small> : names(track)}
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
      {creating && <NewList close={() => create(null)} save={finishList} />}
      <audio
        ref={audio}
        onPlaying={() => {
          play(true);
          remember([track, ...without(recent, track)].slice(0, 80));
        }}
        onPause={() => play(false)}
        onTimeUpdate={(e) => tick(e.target.currentTime)}
        onDurationChange={(e) => {
          if (Number.isFinite(e.target.duration)) length(e.target.duration);
        }}
        onEnded={() => skip(1, true)}
      />
      {panel && (
        <div className="panel">
          <header>
            <h2>{panel}</h2>
            <B label="Close" i={X} onClick={() => show("")} />
          </header>
          {panel === "Settings" ? (
            <>
              <Account user={user} status={status} copyGuest={copyGuest} />
              <p>
                {likes.length} liked songs · {following.length} followed artists
              </p>
              <button className="outline" onClick={() => theme(!dark)}>
                {dark ? "Light" : "Dark"} appearance
              </button>
              <p>
                Music from YouTube Music. Lyrics by LRCLIB with local word
                alignment.
              </p>
            </>
          ) : panel === "Queue" ? (
            rows(queue.length ? queue : home.songs, true)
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
                  </div>
                </div>
                {panel === "Lyrics" && (
                  <div>
                    <label>
                      {lyrics?.pending
                        ? "Aligning words…"
                        : lyrics?.lines.some((l) => l.words)
                          ? "Word sync · estimated"
                          : "Lyrics · LRCLIB"}
                    </label>
                    <div className="lines">
                      {!duration
                        ? "Play the song to load lyrics."
                        : !lyrics
                          ? "Finding lyrics…"
                          : !lyrics.lines.length
                            ? "Synced lyrics unavailable for this recording."
                            : lyrics.lines.map((l, i) => (
                                <button
                                  key={i}
                                  className={i === activeLine ? "current" : ""}
                                  onClick={() => seek(l.at)}
                                >
                                  {l.words?.map((w, j) => (
                                    <span
                                      key={j}
                                      className={w.at <= time ? "sung" : ""}
                                    >
                                      {w.text}{" "}
                                    </span>
                                  )) ||
                                    l.text ||
                                    "♪"}
                                </button>
                              ))}
                    </div>
                  </div>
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
              i={ListPlus}
              onClick={() => {
                setQueue([...(queue.length ? queue : home.songs), menu]);
                options(null);
                toast("Added to queue");
              }}
            >
              Add to queue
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
          </div>
        </div>
      )}
      {notice && <div className="toast">{notice}</div>}
    </div>
  );
}
createRoot(document.getElementById("root")).render(<Root App={App} />);
