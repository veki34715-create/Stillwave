import { PGlite } from "@electric-sql/pglite";
import fs from "node:fs";
import assert from "node:assert/strict";
const db = new PGlite();
const ids = [1, 2, 3].map((i) => "00000000-0000-0000-0000-00000000000" + i);
await db.exec(
  "create schema auth;create table auth.users(id uuid primary key); create role anon;create role authenticated; grant usage on schema auth to authenticated; create function auth.uid() returns uuid language sql as $$select current_setting('sw.uid')::uuid$$;",
);
await db.exec(fs.readFileSync("social.sql", "utf8"));
for (const id of ids) await db.query("insert into auth.users values($1)", [id]);
const as = async (n) =>
  db.exec("set role authenticated; set sw.uid='" + ids[n] + "'");
for (let i = 0; i < 3; i++) {
  await as(i);
  await db.query("insert into sw_profiles(handle) values($1)", ["user" + i]);
}
const count = async () =>
  (await db.query("select * from sw_rooms")).rows.length;
await as(0);
await db.exec(
  "insert into sw_rooms(track,title,artist,position,playing) values('abc01234567','Demo','Artist',42,true)",
);
assert.equal(await count(), 1);
await as(1);
await db.query("insert into sw_links(recipient)values($1)", [ids[0]]);
assert.equal(await count(), 0);
await as(0);
await db.query("insert into sw_links(recipient)values($1)", [ids[1]]);
await as(1);
assert.equal(await count(), 1);
await as(2);
assert.equal(await count(), 0);
assert.equal(
  (await db.query("delete from sw_links returning *")).rows.length,
  0,
);
await as(1);
await db.exec("delete from sw_links");
assert.equal(await count(), 0);
await db.exec("set role anon");
await assert.rejects(db.query("select * from sw_profiles"));
console.log(
  "PASS room isolation, mutual friends, disconnect and guest privacy",
);
await db.close();
