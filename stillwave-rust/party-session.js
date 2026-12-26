const enc = new TextEncoder(),
  dec = new TextDecoder();
const bytes = (s) =>
  Uint8Array.from(atob(s.replaceAll("-", "+").replaceAll("_", "/")), (c) =>
    c.charCodeAt(0),
  );
function token(data) {
  let binary = "";
  for (const byte of new Uint8Array(data)) binary += String.fromCharCode(byte);
  return btoa(binary)
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "");
}
const fingerprint = async (b) =>
  token((await crypto.subtle.digest("SHA-256", b)).slice(0, 16));
const algo = { name: "ECDSA", namedCurve: "P-256" },
  sign = { name: "ECDSA", hash: "SHA-256" };
export const rights = ["play", "pause", "skip", "seek", "volume"];
export function allowed(mode, list = []) {
  return mode === "Full"
    ? [...rights]
    : mode === "Half"
      ? ["pause"]
      : mode === "Custom"
        ? rights.filter((r) => list.includes(r))
        : [];
}
export function song(t) {
  if (!t || t.local || !/^[\w-]{11}$/.test(t.id) || typeof t.name !== "string")
    return null;
  return {
    id: t.id,
    name: t.name.slice(0, 250),
    artists: [{ name: String(t.artists?.[0]?.name || "").slice(0, 150) }],
    img: "https://i.ytimg.com/vi/" + t.id + "/hqdefault.jpg",
  };
}
export function target(state, elapsed, latency) {
  return (
    state.time + (state.playing ? ((elapsed + latency) * state.rate) / 1000 : 0)
  );
}

// A party is scoped to a fresh leader key. Only its fingerprint is shared
// as the invitation. The broker sees a separate topic and encrypted messages.
export async function connectParty(cloud, handle, invite, hooks) {
  const keys = await crypto.subtle.generateKey(algo, false, ["sign", "verify"]);
  const pub = await crypto.subtle.exportKey("raw", keys.publicKey);
  const id = await fingerprint(pub),
    leader = !invite,
    code = invite || id;
  if (!/^[\w-]{22}$/.test(code) || token(bytes(code)) !== code)
    throw Error("Invalid room code");
  const secret = await crypto.subtle.importKey(
    "raw",
    bytes(code),
    "AES-GCM",
    false,
    ["encrypt", "decrypt"],
  );
  const channel = cloud.channel(
    "party-v1-" + (await fingerprint(enc.encode(code))),
  );
  let sequence = 0,
    closed = false,
    joined = false,
    last = performance.now(),
    timer,
    latency = 0;
  let members = [],
    latest,
    received = 0,
    lastRender = "";
  const seen = new Map(),
    participants = new Map(),
    pings = new Map();
  const person = {
    id,
    handle,
    mode: leader ? "Leader" : "Listen only",
    grants: leader ? rights : [],
  };
  if (leader) participants.set(id, person);
  async function send(data) {
    if (closed || !joined) return;
    const message = JSON.stringify({ seq: ++sequence, ...data });
    const signature = await crypto.subtle.sign(
      sign,
      keys.privateKey,
      enc.encode(message),
    );
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const body = await crypto.subtle.encrypt(
      { name: "AES-GCM", iv },
      secret,
      enc.encode(JSON.stringify([token(pub), message, token(signature)])),
    );
    if (!closed)
      await channel.send({
        type: "broadcast",
        event: "party",
        payload: { iv: token(iv), body: token(body) },
      });
  }
  function render() {
    const key = JSON.stringify(members);
    if (key !== lastRender) {
      lastRender = key;
      hooks.members(members);
    }
  }
  function publish(echo) {
    if (!leader || closed) return;
    members = Array.from(
      participants.values(),
      ({ id, handle, mode, grants }) => ({ id, handle, mode, grants }),
    );
    render();
    return send({ type: "state", members, state: hooks.snapshot(), echo });
  }
  function hello() {
    const nonce = crypto.randomUUID();
    pings.set(nonce, performance.now());
    if (pings.size > 6) pings.delete(pings.keys().next().value);
    send({ type: "hello", handle, nonce });
  }
  function follow() {
    if (!leader && latest && !closed)
      hooks.follow(
        latest,
        target(latest, performance.now() - received, latency),
      );
  }
  function finish(reason) {
    if (closed) return;
    closed = true;
    clearInterval(timer);
    cloud.removeChannel(channel);
    hooks.end(reason);
  }
  async function receive({ payload }) {
    try {
      if (closed || payload.body.length > 90000) return;
      const raw = await crypto.subtle.decrypt(
        { name: "AES-GCM", iv: bytes(payload.iv) },
        secret,
        bytes(payload.body),
      );
      const [key, message, sig] = JSON.parse(dec.decode(raw));
      const sender = await fingerprint(bytes(key));
      if (sender === id || (!leader && sender !== code)) return;
      const verification = await crypto.subtle.importKey(
        "raw",
        bytes(key),
        algo,
        false,
        ["verify"],
      );
      if (
        !(await crypto.subtle.verify(
          sign,
          verification,
          bytes(sig),
          enc.encode(message),
        ))
      )
        return;
      const m = JSON.parse(message),
        now = performance.now();
      if (
        closed ||
        !Number.isSafeInteger(m.seq) ||
        m.seq <= (seen.get(sender) || 0)
      )
        return;
      seen.set(sender, m.seq);
      if (leader) {
        const member = participants.get(sender);
        if (
          m.type === "hello" &&
          /^[a-z0-9_]{3,24}$/.test(m.handle) &&
          typeof m.nonce === "string" &&
          m.nonce.length === 36
        ) {
          if (!member && participants.size >= 64) return;
          if (!member)
            participants.set(sender, {
              id: sender,
              handle: m.handle,
              mode: "Listen only",
              grants: [],
              last: now,
            });
          else member.last = now;
          publish(m.nonce);
        } else if (m.type === "leave") {
          participants.delete(sender);
          publish();
        } else if (
          m.type === "command" &&
          member &&
          now - member.last < 16000
        ) {
          const action = m.action;
          if (!member.grants.includes(action === "track" ? "skip" : action))
            return;
          if (
            action === "track" &&
            (!song(m.value) || !member.grants.includes("play"))
          )
            return;
          if (action === "skip" && ![1, -1].includes(m.value)) return;
          if (["seek", "volume"].includes(action) && !Number.isFinite(m.value))
            return;
          hooks.command(action, m.value);
        }
      } else if (m.type === "close") finish("Party ended");
      else if (m.type === "state" && Array.isArray(m.members)) {
        const sent = pings.get(m.echo);
        if (sent != null) {
          latency = Math.min(750, (now - sent) / 2);
          pings.delete(m.echo);
        }
        if (!latest && sent == null) return;
        if (!m.members.some((p) => p.id === id)) return;
        last = now;
        members = m.members;
        render();
        latest = m.state;
        received = now;
        follow();
      }
    } catch {
      /* Invalid packets must not affect playback. */
    }
  }
  channel.on("broadcast", { event: "party" }, receive);
  const api = {
    id,
    leader,
    code: leader ? code : null,
    publish,
    grant(who, mode, list) {
      const p = participants.get(who);
      if (!leader || !p || who === id) return;
      p.mode = mode;
      p.grants = allowed(mode, list);
      publish();
    },
    request(action, value) {
      if (leader) return false;
      const grants = members.find((p) => p.id === id)?.grants || [];
      if (
        !grants.includes(action === "track" ? "skip" : action) ||
        (action === "track" && !grants.includes("play"))
      )
        hooks.notice("The leader has not enabled this control");
      else if (action === "volume" || action === "seek") {
        const queued = trailing.get(action);
        if (queued) queued.value = value;
        else {
          const packet = { type: "command", action, value };
          trailing.set(action, packet);
          setTimeout(() => {
            trailing.delete(action);
            send(packet);
          }, 80);
        }
      } else send({ type: "command", action, value });
      return true;
    },
    async leave() {
      clearInterval(timer);
      try {
        await send({ type: leader ? "close" : "leave" });
      } finally {
        finish("");
      }
    },
  };
  let nextPing = 0;
  const trailing = new Map();
  timer = setInterval(
    () => {
      const now = performance.now();
      if (!leader && now - last > 16000)
        return finish(
          latest ? "Leader disconnected" : "No party found. Check the code.",
        );
      if (!joined) return;
      if (leader) {
        for (const [key, p] of participants)
          if (key !== id && now - p.last > 16000) participants.delete(key);
        publish();
      } else {
        if (now >= nextPing) {
          hello();
          nextPing = now + 4000;
        }
        follow();
      }
    },
    leader ? 1500 : 500,
  );
  channel.subscribe((status) => {
    if (closed) return;
    joined = status === "SUBSCRIBED";
    if (joined) {
      if (leader) publish();
      else {
        hello();
        nextPing = performance.now() + 4000;
      }
    } else if (["CHANNEL_ERROR", "TIMED_OUT", "CLOSED"].includes(status))
      finish("Party connection lost");
  });
  return api;
}
