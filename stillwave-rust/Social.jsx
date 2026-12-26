import React, { useEffect, useRef, useState } from "react";
import { LockKeyhole, Radio, UserRound, Search } from "lucide-react";
import { cloud } from "./cloud.jsx";

export function Social({
  user,
  visible,
  track,
  audio,
  start,
  busy,
  toast,
  open,
  settings,
}) {
  const [me, profile] = useState(null),
    [people, list] = useState([]),
    [links, link] = useState([]),
    [rooms, roomsSet] = useState([]),
    [host, broadcast] = useState(false),
    [guest, listen] = useState(""),
    [loaded, ready] = useState(false),
    [tab, filter] = useState("All"),
    [query, search] = useState(""),
    [err, setError] = useState("");
  const uid = user?.id,
    live = useRef();
  live.current = { track, start, busy };
  useEffect(() => {
    if (!uid || (!visible && !guest && !host)) return;
    let alive = true,
      working = false;
    async function poll() {
      // Nothing to refresh while the window is minimized/hidden; a poll runs
      // as soon as it becomes visible again.
      if (working || document.hidden) return;
      working = true;
      try {
        const r = await cloud.from("sw_rooms").select();
        if (!alive) return;
        if (r.error) {
          setError("Rooms unavailable. Check your connection.");
          return;
        }
        roomsSet(r.data);
        if (guest) {
          const remote = r.data.find((x) => x.host === guest);
          if (!remote) {
            listen("");
            toast("Room closed");
            return;
          }
          const cur = live.current,
            a = audio.current;
          if (!cur.busy) {
            if (remote.track !== cur.track?.id || !a.getAttribute("src")) {
              if (!remote.playing) a.pause();
              else
                await cur.start([
                  {
                    id: remote.track,
                    name: remote.title,
                    artists: [{ name: remote.artist }],
                    img:
                      "https://i.ytimg.com/vi/" +
                      remote.track +
                      "/hqdefault.jpg",
                  },
                ]);
            }
            if (
              alive &&
              a.duration &&
              (remote.playing || remote.track === cur.track?.id)
            ) {
              const pos =
                remote.position +
                (remote.playing
                  ? Math.max(
                      0,
                      Math.min(
                        15,
                        (Date.now() - Date.parse(remote.updated)) / 1000,
                      ),
                    )
                  : 0);
              if (Math.abs(a.currentTime - pos) > 1.3)
                a.currentTime = Math.min(pos, a.duration);
              if (!remote.playing) a.pause();
              else if (a.paused) await a.play();
            }
          }
        }
        if (!visible) return;
        const { data: edges, error } = await cloud.from("sw_links").select();
        if (!alive) return;
        if (error) {
          setError("Could not load connections. Please try again.");
          return;
        }
        link(edges);
        const ids = [
          ...new Set([uid, ...edges.flatMap((x) => [x.sender, x.recipient])]),
        ];
        const profiles = await cloud.from("sw_profiles").select().in("id", ids);
        if (!alive) return;
        if (profiles.error) {
          setError("Could not load profiles. Please try again.");
          return;
        }
        const own = profiles.data.find((x) => x.id === uid);
        profile(own);
        ready(true);
        if (!own) {
          broadcast(false);
          listen("");
        }
        let all = profiles.data;
        if (/^[a-z0-9_]{2,24}$/.test(query)) {
          const matches = await cloud
            .from("sw_profiles")
            .select()
            .like("handle", query.replaceAll("_", "\\_") + "%")
            .limit(15);
          all = all.concat(matches.data || []);
        }
        if (alive) {
          list([
            ...new Map(
              all.filter((p) => p.id !== uid).map((x) => [x.id, x]),
            ).values(),
          ]);
          setError("");
        }
      } catch {
        if (alive) setError("Could not connect");
      } finally {
        working = false;
      }
    }
    const onVisible = () => {
      if (!document.hidden) poll();
    };
    document.addEventListener("visibilitychange", onVisible);
    poll();
    const timer = setInterval(poll, guest ? 2000 : 5000);
    return () => {
      alive = false;
      document.removeEventListener("visibilitychange", onVisible);
      clearInterval(timer);
    };
  }, [uid, visible, guest, query, host]);
  useEffect(() => {
    if (!host || !uid) return;
    let alive = true,
      chain = Promise.resolve();
    const a = audio.current;
    const send = () => {
      chain = chain.then(async () => {
        const t = live.current.track;
        if (t?.local) {
          broadcast(false);
          return;
        }
        if (!alive || !t || !a.getAttribute("src")) return;
        const { error } = await cloud.from("sw_rooms").upsert({
          host: uid,
          track: t.id,
          title: t.name.slice(0, 250),
          artist: (t.artists[0]?.name || "").slice(0, 150),
          position: a.currentTime,
          playing: !a.paused,
          updated: new Date().toISOString(),
        });
        if (error && alive) {
          broadcast(false);
          toast("Sharing unavailable");
        }
      });
    };
    const events = ["playing", "pause", "seeked"];
    events.forEach((e) => a.addEventListener(e, send));
    send();
    const timer = setInterval(send, 4000);
    return () => {
      alive = false;
      clearInterval(timer);
      events.forEach((e) => a.removeEventListener(e, send));
      chain.then(() => cloud.from("sw_rooms").delete().eq("host", uid));
    };
  }, [uid, host]);
  async function apply(request) {
    const { error } = await request;
    if (error)
      return toast(
        error.code === "23505"
          ? "That name is taken"
          : "Could not save changes",
      );
    search("");
    const [p, e] = await Promise.all([
      cloud.from("sw_profiles").select().eq("id", uid).maybeSingle(),
      cloud.from("sw_links").select(),
    ]);
    profile(p.data);
    link(e.data || []);
    toast("Saved");
  }
  if (!visible)
    return host || guest ? (
      <button className="sharing" onClick={open}>
        {host ? "Sharing music" : "Listening together"} · Manage
      </button>
    ) : null;
  if (!uid)
    return (
      <div className="studio friends">
        <div className="friendIntro">
          <Radio />
          <h2>Listen together</h2>
          <p>Sign in under Settings to find friends and listen together.</p>
          <button className="primary" onClick={settings}>
            Open settings
          </button>
        </div>
      </div>
    );
  if (!loaded) return <p role="status">{err || "Loading profile..."}</p>;
  const shown = people.filter((p) => {
    if (query && !p.handle.startsWith(query)) return false;
    const incoming = links.some((e) => e.sender === p.id),
      outgoing = links.some((e) => e.recipient === p.id);
    if (tab === "Requests") return incoming && !outgoing;
    if (tab === "Friends") return incoming && outgoing;
    if (tab === "Live") return rooms.some((r) => r.host === p.id);
    return true;
  });
  return (
    <section className="studio friends">
      {err && <p role="alert">{err}</p>}
      <ProfileEditor
        key={me?.id || "new"}
        me={me}
        save={(handle, bio) =>
          apply(cloud.from("sw_profiles").upsert({ id: uid, handle, bio }))
        }
      />
      {me && (
        <>
          <button
            className="outline"
            onClick={() => {
              if (
                confirm(
                  "Remove your public profile and all friend connections?",
                )
              ) {
                broadcast(false);
                listen("");
                apply(cloud.from("sw_profiles").delete().eq("id", uid));
              }
            }}
          >
            Remove profile
          </button>
          <h3>Listen together</h3>
          <p>
            Share your current track and playback position with accepted friends
            until you stop or exit.
          </p>
          {guest ? (
            <button className="primary" onClick={() => listen("")}>
              Leave room
            </button>
          ) : (
            <button
              className="primary"
              disabled={
                track?.local || (!host && !audio.current?.getAttribute("src"))
              }
              onClick={() => broadcast(!host)}
            >
              {host ? "Stop sharing" : "Start room"}
            </button>
          )}
          <h3>Find listeners</h3>
          <div className="friendSearch">
            <Search size={18} />
            <input
              placeholder="Find a public name"
              aria-label="Find a public name"
              value={query}
              onChange={(e) =>
                search(e.target.value.toLowerCase().replace(/^@/, "").trim())
              }
            />
          </div>
          <div className="rack tabs">
            {["All", "Friends", "Requests", "Live"].map((t) => (
              <button
                key={t}
                aria-pressed={tab === t}
                onClick={() => filter(t)}
              >
                {t}
              </button>
            ))}
          </div>
          {!shown.length && (
            <p>
              {tab === "Live"
                ? "No friends are sharing music right now."
                : tab === "Requests"
                  ? "No pending requests."
                  : query
                    ? "No matching listeners."
                    : "Search by public name to add friends."}
            </p>
          )}
          {shown.map((p) => {
            const out = links.some((e) => e.recipient === p.id),
              inc = links.some((e) => e.sender === p.id),
              room = rooms.find((r) => r.host === p.id);
            const remove = () =>
              apply(
                cloud
                  .from("sw_links")
                  .delete()
                  .or("sender.eq." + p.id + ",recipient.eq." + p.id),
              );
            return (
              <div key={p.id} className="row">
                <div className="info">
                  <strong>@{p.handle}</strong>
                  <p>{room ? room.title + " · " + room.artist : p.bio}</p>
                </div>
                {room && !host && guest !== p.id && (
                  <button className="primary" onClick={() => listen(p.id)}>
                    Join
                  </button>
                )}
                <button
                  className="outline"
                  onClick={
                    out
                      ? remove
                      : () =>
                          apply(
                            cloud.from("sw_links").insert({ recipient: p.id }),
                          )
                  }
                >
                  {out
                    ? inc
                      ? "Unfriend"
                      : "Cancel request"
                    : inc
                      ? "Accept"
                      : "Add friend"}
                </button>
                {inc && !out && <button onClick={remove}>Decline</button>}
              </div>
            );
          })}
        </>
      )}
    </section>
  );
}

function ProfileEditor({ me, save }) {
  const [handle, setHandle] = useState(me?.handle || ""),
    [bio, setBio] = useState(me?.bio || ""),
    [saving, setSaving] = useState(false);
  const valid = /^[a-z0-9_]{3,24}$/.test(handle);
  return (
    <form
      className="friendEditor"
      onSubmit={async (e) => {
        e.preventDefault();
        if (!valid || saving) return;
        setSaving(true);
        try {
          await save(handle, bio.trim());
        } finally {
          setSaving(false);
        }
      }}
    >
      <div className="profilePreview">
        <div className="profileBadge">
          {handle ? handle[0].toUpperCase() : <UserRound />}
        </div>
        <div>
          <b>{handle ? "@" + handle : "Your listening profile"}</b>
          <p>{bio || "Add a few words about your taste in music."}</p>
        </div>
      </div>
      <div className="friendFields">
        <label>
          Public name
          <span className="handleInput">
            @
            <input
              aria-label="Public handle"
              name="handle"
              value={handle}
              placeholder="your_name"
              required
              pattern="[a-z0-9_]{3,24}"
              maxLength={24}
              autoComplete="off"
              onChange={(e) =>
                setHandle(e.target.value.toLowerCase().replace(/^@/, ""))
              }
            />
          </span>
          <small className={handle && !valid ? "invalid" : ""}>
            3 to 24 lowercase letters, numbers or underscores
          </small>
        </label>
        <label>
          About you
          <textarea
            aria-label="Bio"
            name="bio"
            value={bio}
            placeholder="What's on repeat?"
            maxLength={160}
            rows={3}
            onChange={(e) => setBio(e.target.value)}
          />
          <small>{bio.length} / 160</small>
        </label>
      </div>
      <div className="friendBottom">
        <LockKeyhole />
        <p>
          Your library stays private.{" "}
          {me
            ? "Only signed-in listeners can see your profile."
            : "Only signed-in listeners can see your profile once you publish it."}
        </p>
        <button className="primary" disabled={!valid || saving}>
          {saving ? "Saving..." : me ? "Save profile" : "Publish profile"}
        </button>
      </div>
    </form>
  );
}
