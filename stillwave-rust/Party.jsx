import React, { useEffect, useRef, useState } from "react";
import { cloud } from "./cloud.jsx";
import { connectParty, rights, song } from "./party-session.js";

export function useParty({
  me,
  uid,
  track,
  audio,
  busy,
  start,
  toast,
  control,
  skip,
  seek,
  setVolume,
  volume,
  rate,
  reset,
}) {
  const [party, setParty] = useState(null),
    [members, setMembers] = useState([]),
    [opening, setOpening] = useState(false);
  const live = useRef(),
    generation = useRef(0);
  live.current = {
    track,
    busy,
    start,
    toast,
    skip,
    seek,
    setVolume,
    volume,
    rate,
    reset,
  };
  useEffect(() => {
    if (!party) return;
    const a = audio.current;
    let pending;
    const update = () => {
      if (!pending)
        pending = setTimeout(() => {
          pending = null;
          party.publish();
        }, 45);
    };
    const events = [
      "playing",
      "pause",
      "seeked",
      "waiting",
      "ratechange",
      "volumechange",
      "ended",
    ];
    if (party.leader) events.forEach((e) => a.addEventListener(e, update));
    return () => {
      clearTimeout(pending);
      events.forEach((e) => a.removeEventListener(e, update));
    };
  }, [party]);
  useEffect(() => {
    if (party?.leader) party.publish();
  }, [track?.id, busy, party]);
  useEffect(
    () => () => {
      generation.current++;
      control.current?.leave();
      control.current = null;
    },
    [uid],
  );
  async function enter(invite) {
    if (opening || control.current) return;
    if (!invite && track?.local)
      return toast("Select an online track before starting a party");
    const run = ++generation.current;
    setOpening(true);
    const a = audio.current,
      original = live.current.volume;
    let accepted = false,
      remote = null,
      loading = false,
      retryAfter = 0,
      previous = "",
      remoteVolume = null,
      waiting = false;
    const buffering = () => {
        waiting = true;
      },
      playing = () => {
        waiting = false;
      };
    a.addEventListener("waiting", buffering);
    a.addEventListener("playing", playing);
    function detach() {
      a.removeEventListener("waiting", buffering);
      a.removeEventListener("playing", playing);
    }
    try {
      const session = await connectParty(cloud, me.handle, invite, {
        members: (rows) => {
          if (run !== generation.current) return;
          if (invite && !accepted) {
            accepted = true;
            live.current.reset();
          }
          setMembers(rows);
        },
        notice: toast,
        end: (reason) => {
          detach();
          if (run !== generation.current) return;
          generation.current++;
          control.current = null;
          if (invite && accepted) {
            live.current.reset();
            live.current.setVolume(original);
            a.playbackRate = live.current.rate;
          }
          setParty(null);
          setMembers([]);
          setOpening(false);
          if (reason) toast(reason);
        },
        snapshot() {
          const v = live.current;
          return {
            track: a.getAttribute("src") || v.busy ? song(v.track) : null,
            time: a.currentTime,
            rate: a.playbackRate,
            playing:
              !v.busy && !waiting && !a.paused && !a.ended && a.readyState >= 2,
            volume: a.volume,
            busy: v.busy,
          };
        },
        command(action, value) {
          const v = live.current;
          if (action === "volume") v.setVolume(Math.min(1, Math.max(0, value)));
          else if (action === "pause") {
            if (v.busy) v.reset();
            else a.pause();
          } else if (action === "skip") v.skip(value);
          else if (action === "track") v.start([song(value)]);
          else if (action === "seek" && Number.isFinite(a.duration))
            v.seek(Math.max(0, Math.min(value, a.duration)));
          else if (action === "play" && a.paused && !v.busy) {
            if (!a.getAttribute("src") || a.error) {
              if (v.track) v.start([v.track]);
            } else a.play().catch(() => toast("Press Play to resume"));
          }
        },
        follow(s, pos) {
          if (run !== generation.current) return;
          const v = live.current;
          remote = s.track && {
            id: s.track.id,
            playing: s.playing && !s.busy,
            position: pos,
          };
          if (s.volume !== remoteVolume) {
            remoteVolume = s.volume;
            v.setVolume(s.volume);
          }
          if (!s.track || s.busy) {
            if (!a.paused) a.pause();
            return;
          }
          if (loading || v.busy) return;
          if (previous !== s.track.id) {
            previous = s.track.id;
            retryAfter = 0;
          }
          if (s.track.id !== v.track?.id || !a.getAttribute("src") || a.error) {
            if (performance.now() < retryAfter) {
              a.pause();
              return;
            }
            loading = true;
            v.start([s.track], 0, false, pos, () => remote).finally(() => {
              loading = false;
              retryAfter = a.getAttribute("src")
                ? 0
                : performance.now() + 15000;
            });
            return;
          }
          if (!Number.isFinite(a.duration)) return;
          const diff = pos - a.currentTime;
          if (!a.seeking && Math.abs(diff) > (s.playing ? 0.25 : 0.045))
            a.currentTime = Math.max(0, Math.min(pos, a.duration));
          const speed =
            s.rate *
            (s.playing && Math.abs(diff) > 0.04 && Math.abs(diff) <= 0.25
              ? 1 + Math.sign(diff) * 0.035
              : 1);
          if (Math.abs(speed - a.playbackRate) > 0.001) a.playbackRate = speed;
          if (!s.playing) {
            if (!a.paused) a.pause();
          } else if (a.paused && !a.ended) a.play().catch(() => {});
        },
      });
      if (run !== generation.current) {
        session.leave();
        return;
      }
      control.current = session;
      setParty(session);
    } catch {
      detach();
      toast("Check the party code and try again.");
    } finally {
      if (run === generation.current) setOpening(false);
    }
  }
  return { party, members, opening, enter };
}

export function Party({
  party,
  members,
  opening,
  enter,
  toast,
  volume,
  adjust,
}) {
  const [invite, setInvite] = useState("");
  if (!party)
    return (
      <div className="partyBox">
        <h3>Listen together</h3>
        <p>
          Start a private party or join with a leader’s code. Shared playback
          uses online tracks.
        </p>
        <button
          className="primary"
          disabled={opening}
          onClick={() => enter("")}
        >
          Start party
        </button>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const code = invite.trim();
            if (code) {
              enter(code);
              setInvite("");
            }
          }}
        >
          <input
            placeholder="Paste party code"
            aria-label="Party code"
            autoComplete="off"
            maxLength={32}
            value={invite}
            onChange={(e) => setInvite(e.target.value)}
          />
          <button className="outline" disabled={!invite.trim() || opening}>
            Join
          </button>
        </form>
      </div>
    );
  const own = members.find((p) => p.id === party.id);
  const canVolume = party.leader || own?.grants.includes("volume");
  return (
    <div className="partyBox">
      <div className="partyLine">
        <h3>{members.length ? "Listening together" : "Connecting…"}</h3>
        <button className="outline" onClick={() => party.leave()}>
          {party.leader ? "End party" : "Leave"}
        </button>
      </div>
      {party.leader && !!members.length && (
        <>
          <small>Private invite · Share only with people you trust</small>
          <div className="partyLine">
            <input
              aria-label="Leader invite code"
              readOnly
              value={party.code}
              onFocus={(e) => e.target.select()}
            />
            <button
              className="outline"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(party.code);
                  toast("Code copied");
                } catch {
                  toast("Select the code and press Ctrl+C");
                }
              }}
            >
              Copy
            </button>
          </div>
        </>
      )}
      {own && (
        <label>
          Party volume · {Math.round(volume * 100)}%
          <input
            type="range"
            min="0"
            max="1"
            step=".01"
            disabled={!canVolume}
            value={volume}
            onChange={(e) => adjust(+e.target.value)}
          />
        </label>
      )}
      <strong>Members · {members.length}</strong>
      {members.map((p, i) => (
        <div className="partyMember" key={p.id}>
          <div className="partyLine">
            <strong>
              @{p.handle}
              {members.filter((x) => x.handle === p.handle).length > 1
                ? " · " + p.id.slice(0, 5)
                : ""}
              {p.id === party.id ? " (you)" : ""}
            </strong>
            {party.leader && i > 0 ? (
              <select
                aria-label={"Access for " + p.handle}
                value={p.mode}
                onChange={(e) => party.grant(p.id, e.target.value, p.grants)}
              >
                <option>Listen only</option>
                <option value="Half">Half · pause only</option>
                <option value="Full">Full access</option>
                <option>Custom</option>
              </select>
            ) : (
              <small>{p.mode === "Half" ? "Pause only" : p.mode}</small>
            )}
          </div>
          {p.mode === "Custom" && (
            <div className="partyRights">
              {rights.map((r) => (
                <label key={r}>
                  <input
                    type="checkbox"
                    checked={p.grants.includes(r)}
                    disabled={!party.leader}
                    onChange={(e) =>
                      party.grant(
                        p.id,
                        "Custom",
                        e.target.checked
                          ? [...p.grants, r]
                          : p.grants.filter((g) => g !== r),
                      )
                    }
                  />
                  {r}
                </label>
              ))}
            </div>
          )}
        </div>
      ))}
      <small>
        Only the leader can change permissions. A new session requires a new
        code.
      </small>
    </div>
  );
}
