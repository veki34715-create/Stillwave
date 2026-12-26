import {
  connectParty,
  allowed,
  rights,
  target,
  song,
} from "./party-session.js";
import assert from "node:assert/strict";
import { createClient } from "@supabase/supabase-js";
import fs from "node:fs";
const remote = process.env.STILLWAVE_REALTIME_TEST === "1";
const [url, key] = fs
  .readFileSync("cloud.jsx", "utf8")
  .match(/https:\/\/[^"]+|sb_publishable_[^"]+/g);
const bus = new Set();
function client() {
  if (remote)
    return createClient(url, key, { auth: { persistSession: false } });
  return {
    channel(topic) {
      const c = {
        topic,
        on(_, filter, fn) {
          c.fn = fn;
          return c;
        },
        subscribe(fn) {
          bus.add(c);
          queueMicrotask(() => fn("SUBSCRIBED"));
        },
        async send(packet) {
          for (const other of bus)
            if (other !== c && other.topic === topic) other.fn(packet);
        },
      };
      return c;
    },
    removeChannel(c) {
      bus.delete(c);
    },
  };
}
const wait = async (predicate) => {
  const t = Date.now();
  while (!predicate()) {
    if (Date.now() - t > 10000) throw Error("Timed out");
    await new Promise((r) => setTimeout(r, 40));
  }
};
assert.deepEqual(allowed("Half"), ["pause"]);
assert.deepEqual(allowed("Full"), rights);
assert.deepEqual(allowed("Custom", ["volume", "bad"]), ["volume"]);
assert.equal(target({ time: 10, playing: true, rate: 1.5 }, 100, 100), 10.3);
assert.equal(song({ local: true, id: "12345678901", name: "file" }), null);
let rows = {},
  commands = [],
  left = [],
  blocked = 0;
function join(handle, code, cloud = client()) {
  return connectParty(cloud, handle, code, {
    members: (m) => (rows[handle] = m),
    notice: () => blocked++,
    end: () => left.push(handle),
    command: (a, v) => commands.push([a, v]),
    snapshot: () => ({ time: 12, rate: 1, playing: true }),
    follow: () => {},
  });
}
const leader = await join("leader", "");
await wait(() => rows.leader);
const guest = await join("guest", leader.code),
  other = await join("other", leader.code);
await wait(
  () =>
    Object.values(rows).length === 3 &&
    Object.values(rows).every((r) => r.length === 3),
);
assert.equal(guest.code, null);
await assert.rejects(join("invalid", "bad"));
guest.request("play");
assert.equal(blocked, 1);
leader.grant(guest.id, "Half");
await wait(() => rows.guest.some((p) => p.mode === "Half"));
guest.request("skip", 1);
guest.request("pause");
await wait(() => commands.length === 1);
assert.equal(commands[0][0], "pause");
leader.grant(guest.id, "Custom", ["seek", "volume"]);
await wait(() => rows.guest.some((p) => p.mode === "Custom"));
guest.request("play");
guest.request("seek", 22);
await wait(() => commands.length === 2);
guest.request("volume", 0.7);
await wait(() => commands.length === 3);
leader.grant(guest.id, "Full");
await wait(() => rows.guest.some((p) => p.mode === "Full"));
guest.request("skip", 1);
await wait(() => commands.length === 4);
assert.deepEqual(commands.slice(1), [
  ["seek", 22],
  ["volume", 0.7],
  ["skip", 1],
]);
assert.equal(blocked, 3);
// Simulate a modified client claiming privileges that were just revoked.
leader.grant(guest.id, "Listen only");
await wait(
  () => rows.guest.find((p) => p.id === guest.id).mode === "Listen only",
);
rows.guest.find((p) => p.id === guest.id).grants.push("play");
guest.request("play");
await new Promise((r) => setTimeout(r, 500));
assert.equal(commands.length, 4);
await other.leave();
await wait(() => rows.guest.length === 2);
await leader.leave();
await wait(() => left.includes("guest"));
console.log(
  "PASS 3 clients, roster, presets, custom seek/volume, skip, leave, close",
  remote ? "live" : "local",
);
process.exit(0);
