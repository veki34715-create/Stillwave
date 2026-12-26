import React, { useEffect, useRef, useState } from "react";
import { createClient } from "@supabase/supabase-js";
export const cloud = createClient(
  "https://zsflblkuqbcwhglrdnlu.supabase.co",
  "sb_publishable_8J09lBfFrzDoVnPAz0Sjeg_d9RuyDN6",
  { auth: { detectSessionInUrl: false } },
);
const sections = ["liked", "recent", "albums", "following", "lists"];
const table = () => cloud.from("stillwave_library");
function read(key, fallback) {
  try {
    const value = JSON.parse(localStorage.getItem(key) ?? "null");
    if (fallback === null || Array.isArray(fallback))
      return Array.isArray(value) ? value : fallback;
    return Array.isArray(value?.items) &&
      (!value.dirty || Array.isArray(value.base))
      ? value
      : fallback;
  } catch {
    return fallback;
  }
}
const eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export function Root({ App }) {
  const [user, set] = useState(undefined);
  useEffect(() => {
    const { data } = cloud.auth.onAuthStateChange((_, s) =>
      set(s?.user || null),
    );
    return () => data.subscription.unsubscribe();
  }, []);
  return user === undefined ? (
    <p>Opening Stillwave…</p>
  ) : (
    <App key={user?.id || "guest"} user={user} />
  );
}

// Reapply local additions, removals and playlist edits on the latest remote revision.
function merge(base, local, remote, section) {
  const map = (a) => new Map(a.map((x) => [x.id, x]));
  const old = map(base),
    mine = map(local),
    theirs = map(remote);
  const result = remote.filter((x) => !old.has(x.id) || mine.has(x.id));
  const additions = [];
  for (const x of local) {
    const first = old.get(x.id),
      other = theirs.get(x.id);
    if (!first && !other) additions.push(x);
    else if (first && other && section === "lists" && !eq(first, x)) {
      const songs = merge(first.songs, x.songs, other.songs, "songs");
      result[result.indexOf(other)] = { ...x, songs };
    }
  }
  if (section === "recent")
    return [
      ...new Map([...local, ...remote].map((x) => [x.id, x])).values(),
    ].slice(0, 80);
  return section === "lists"
    ? [...result, ...additions]
    : [...additions, ...result];
}
export function useLibrary(user) {
  const prefix = user ? "sw:" + user.id + ":" : "";
  const [version, redraw] = useState(0);
  const [status, message] = useState("Connecting…");
  const storage = useRef(null);
  if (!storage.current)
    storage.current = Object.fromEntries(
      sections.map((key) => [
        key,
        user
          ? read(prefix + key, { items: [], dirty: false, base: [] })
          : { items: read(key, key === "lists" ? null : []) },
      ]),
    );
  const store = storage.current;
  const signal = useRef(() => {});
  function persist(key) {
    const rec = store[key];
    try {
      localStorage.setItem(
        prefix + key,
        JSON.stringify(user ? rec : rec.items),
      );
    } catch {
      message("Device storage full. Changes may not persist locally.");
    }
  }
  function field(key) {
    return [
      store[key].items,
      (fn) => {
        const rec = store[key];
        const items = typeof fn === "function" ? fn(rec.items) : fn;
        if (items === rec.items) return;
        if (!rec.dirty) rec.base = rec.items || [];
        rec.items = items;
        rec.dirty = true;
        persist(key);
        redraw((n) => n + 1);
        if (user) {
          message("Syncing…");
          signal.current();
        }
      },
    ];
  }
  useEffect(() => {
    if (!user) return;
    let closed = false,
      busy = false,
      timer;
    function schedule() {
      clearTimeout(timer);
      timer = setTimeout(sync, 240);
    }
    signal.current = schedule;
    async function sync() {
      if (closed || busy || document.hidden) return;
      busy = true;
      try {
        const { data, error } = await table()
          .select("section,items,revision")
          .eq("owner", user.id);
        if (error) throw error;
        if (closed) return;
        for (const key of sections) {
          const rec = store[key],
            remote = data.find((x) => x.section === key);
          if (!rec.dirty) {
            if (remote && rec.revision !== remote.revision) {
              store[key] = {
                items: remote.items,
                revision: remote.revision,
                dirty: false,
              };
              persist(key);
              redraw((n) => n + 1);
            }
            continue;
          }
          const original = rec.items;
          const items =
            remote && rec.revision !== remote.revision
              ? merge(rec.base, original, remote.items, key)
              : original;
          const revision = crypto.randomUUID();
          const req = remote
            ? table()
                .update({ items, revision })
                .eq("owner", user.id)
                .eq("section", key)
                .eq("revision", remote.revision)
            : table().insert({ owner: user.id, section: key, items, revision });
          const saved = await req.select("revision");
          if (closed) return;
          if (
            saved.error?.code === "23505" ||
            (!saved.error && !saved.data.length)
          ) {
            schedule();
            continue;
          }
          if (saved.error) throw saved.error;
          store[key] =
            rec.items === original
              ? { items, revision, dirty: false }
              : {
                  ...rec,
                  base: items,
                  items: merge(original, rec.items, items, key),
                  revision,
                };
          persist(key);
          redraw((n) => n + 1);
        }
        if (sections.some((key) => store[key].dirty)) {
          schedule();
          message("Syncing…");
        } else message("Synced");
      } catch {
        message("Sync paused · retrying automatically");
      } finally {
        busy = false;
      }
    }
    const onVisible = () => {
      if (!document.hidden) sync();
    };
    sync();
    const interval = setInterval(sync, 20000);
    window.addEventListener("focus", sync);
    window.addEventListener("online", sync);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      closed = true;
      clearInterval(interval);
      clearTimeout(timer);
      window.removeEventListener("focus", sync);
      window.removeEventListener("online", sync);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [user?.id]);
  function copyGuest() {
    for (const k of sections) {
      const rows = read(k, []);
      if (rows.length)
        field(k)[1]((items) => [
          ...items,
          ...rows.filter((x) => !items.some((y) => y.id === x.id)),
        ]);
    }
  }
  return { field, status, copyGuest };
}
export function Account({ user, status, copyGuest }) {
  const [signup, change] = useState(false),
    [name, set] = useState(""),
    [password, pass] = useState(""),
    [error, fail] = useState(""),
    [busy, wait] = useState(false);
  async function submit(e) {
    e.preventDefault();
    wait(true);
    fail("");
    try {
      const credentials = {
        email: name.toLowerCase() + "@accounts.stillwave.invalid",
        password,
      };
      const r = signup
        ? await cloud.auth.signUp(credentials)
        : await cloud.auth.signInWithPassword(credentials);
      if (r.error) throw r.error;
      if (!r.data.session)
        throw Error("Sign-in unavailable. Please try again later.");
    } catch (e) {
      fail(e.message.replace(/email/i, "username"));
    } finally {
      wait(false);
    }
  }
  return (
    <div className="account">
      {user ? (
        <>
          <h2>{user.email?.split("@")[0]}</h2>
          <details>
            <summary>Password & sessions</summary>
            <form
              onSubmit={async (e) => {
                e.preventDefault();
                if (busy) return;
                wait(true);
                try {
                  const r = await cloud.auth.updateUser({ password });
                  fail(r.error?.message || "Password changed");
                  pass("");
                } finally {
                  wait(false);
                }
              }}
            >
              <input
                required
                type="password"
                aria-label="New password"
                placeholder="New password"
                autoComplete="new-password"
                minLength={8}
                value={password}
                onChange={(e) => pass(e.target.value)}
              />
              <button disabled={busy} className="outline">
                Change password
              </button>
            </form>
            <button
              className="link"
              onClick={async () => {
                const { error } = await cloud.auth.signOut({ scope: "others" });
                fail(error?.message || "Other sessions signed out");
              }}
            >
              Sign out other devices
            </button>
          </details>
          <p>
            {status} · Likes, playlists, albums, artists and listening history
            sync across devices.
          </p>
          <div className="actions">
            <button className="outline" onClick={copyGuest}>
              Copy guest library
            </button>
            <button
              className="primary"
              onClick={async () => {
                const { error } = await cloud.auth.signOut({ scope: "local" });
                if (error) fail(error.message);
              }}
            >
              Sign out
            </button>
          </div>
        </>
      ) : (
        <>
          <h2>{signup ? "Create account" : "Sign in"}</h2>
          <p>
            Sync your music library across devices or keep listening as a guest.
          </p>
          <form onSubmit={submit}>
            <input
              required
              autoComplete="username"
              pattern="[a-zA-Z0-9_]{3,30}"
              title="3 to 30 letters, numbers or underscores"
              aria-label="Username"
              placeholder="Username"
              value={name}
              onChange={(e) => set(e.target.value)}
            />
            <input
              required
              autoComplete={signup ? "new-password" : "current-password"}
              type="password"
              aria-label="Password"
              minLength={10}
              maxLength={70}
              placeholder="Password (10+ characters)"
              value={password}
              onChange={(e) => pass(e.target.value)}
            />
            {signup && (
              <small>
                Keep your password safe. Username accounts have no email
                recovery.
              </small>
            )}
            <button className="primary" disabled={busy}>
              {busy ? "Connecting…" : signup ? "Create account" : "Sign in"}
            </button>
          </form>
          <button
            className="link"
            onClick={() => {
              change(!signup);
              fail("");
            }}
          >
            {signup ? "Already registered? Sign in" : "Create account"}
          </button>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
