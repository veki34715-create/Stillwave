import { useEffect, useState } from "react";
function openStore(name) {
  return new Promise((resolve, reject) => {
    const db = indexedDB.open("offline:" + name, 1);
    db.onupgradeneeded = () => {
      db.result.createObjectStore("audio");
      db.result.createObjectStore("tracks");
    };
    db.onerror = () => reject(db.error);
    db.onsuccess = () => resolve(db.result);
  });
}
export function useOffline(name) {
  const [db] = useState(() => openStore(name)),
    [tracks, set] = useState([]);
  async function read(table, key) {
    const store = (await db).transaction(table).objectStore(table);
    const req = key ? store.get(key) : store.getAll();
    return new Promise((res, rej) => {
      req.onsuccess = () => res(req.result);
      req.onerror = () => rej(req.error);
    });
  }
  useEffect(() => {
    read("tracks")
      .then(set)
      .catch(() => {});
  }, []);
  async function save(track, blob) {
    const tx = (await db).transaction(["tracks", "audio"], "readwrite");
    for (const [name, value] of [
      ["tracks", track],
      ["audio", blob],
    ]) {
      const store = tx.objectStore(name);
      if (blob) store.put(value, track.id);
      else store.delete(track.id);
    }
    await new Promise((res, rej) => {
      tx.oncomplete = res;
      tx.onabort = () => rej(tx.error);
    });
    set(await read("tracks"));
  }
  async function loadFiles(files) {
    for (const f of files) {
      if (!f.type.startsWith("audio/")) throw Error();
      await save(
        {
          id: "local-" + crypto.randomUUID(),
          local: true,
          name: f.name.replace(/\.[^.]+$/, ""),
          artists: [{ name: "On this device" }],
        },
        f,
      );
    }
  }
  async function download(t) {
    const r = await fetch("/api/audio/" + t.id);
    if (!r.ok) throw Error();
    const b = await r.blob();
    if (!b.size) throw Error();
    await save(t, b);
  }
  return { tracks, save, download, loadFiles, blob: (id) => read("audio", id) };
}
