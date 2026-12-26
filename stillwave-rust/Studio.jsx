import React, { useEffect, useRef, useState } from "react";
const hz = [60, 230, 910, 3600, 14000];
const presets = {
  Flat: [0, 0, 0, 0, 0],
  Bass: [6, 3, -1, 0, 1],
  Vocal: [-3, -1, 3, 4, 0],
  Air: [-2, 0, 0, 2, 5],
  Rock: [4, 2, -2, 2, 4],
};
export function useSound(audio, settings) {
  const graph = useRef();
  useEffect(() => {
    const a = audio.current;
    a.defaultPlaybackRate = a.playbackRate = settings.rate;
    a.preservesPitch = !settings.vinyl;
    if (!graph.current && settings.eq.some(Boolean)) {
      const ctx = new AudioContext(),
        source = ctx.createMediaElementSource(a);
      const filters = hz.map((v, i) => {
        const f = ctx.createBiquadFilter();
        f.frequency.value = v;
        f.type = i === 0 ? "lowshelf" : i === hz.length - 1 ? "highshelf" : "peaking";
        return f;
      });
      const gain = ctx.createGain();
      filters
        .reduce((p, n) => p.connect(n), source)
        .connect(gain)
        .connect(ctx.destination);
      graph.current = { ctx, filters, gain };
      a.addEventListener("play", () => ctx.resume());
    }
    if (graph.current) {
      const { ctx, filters, gain } = graph.current;
      ctx.resume();
      filters.forEach((f, i) =>
        f.gain.setTargetAtTime(settings.eq[i], ctx.currentTime, 0.02),
      );
      gain.gain.setTargetAtTime(
        10 ** (-Math.max(0, ...settings.eq) / 20),
        ctx.currentTime,
        0.02,
      );
    }
  }, [settings]);
  useEffect(() => {
    const sink = settings.output || "";
    if (graph.current?.ctx.setSinkId)
      graph.current.ctx.setSinkId(sink).catch(() => {});
    else audio.current.setSinkId?.(sink).catch(() => {});
  }, [settings.output, settings.eq]);
}
export function Studio({
  discord,
  connect,
  audio,
  prefs,
  set,
  track,
  toast,
  deadline,
  sleep,
}) {
  const [storage, stats] = useState(null),
    [version, update] = useState("");
  const [devices, outputs] = useState([]),
    [client, enter] = useState(discord);
  useEffect(() => {
    navigator.mediaDevices
      ?.enumerateDevices()
      .then((list) =>
        outputs(list.filter((d) => d.kind === "audiooutput" && d.deviceId)),
      )
      .catch(() => {});
  }, []);
  const change = (o) => set({ ...prefs, ...o });
  useEffect(() => {
    fetch("/api/storage")
      .then((r) => r.json())
      .then(stats)
      .catch(() => {});
  }, []);
  return (
    <div className="studio">
      <h3>Sound</h3>
      <section>
        <div className="rack">
          <strong>Speed · {prefs.rate.toFixed(2)}×</strong>
          <input
            type="range"
            min=".5"
            max="2"
            step=".05"
            aria-label="Speed"
            value={prefs.rate}
            onChange={(e) => change({ rate: +e.target.value })}
          />
          <button onClick={() => change({ rate: 1 })}>Reset</button>
        </div>
        <div className="rack">
          <button
            aria-pressed={prefs.vinyl}
            onClick={() => change({ vinyl: !prefs.vinyl })}
          >
            Pitch follows speed
          </button>
          <select
            aria-label="Equalizer preset"
            value={
              Object.keys(presets).find(
                (k) => String(presets[k]) === String(prefs.eq),
              ) || "Custom"
            }
            onChange={(e) => change({ eq: presets[e.target.value] })}
          >
            <option disabled>Custom</option>
            {Object.keys(presets).map((k) => (
              <option key={k}>{k}</option>
            ))}
          </select>
        </div>
        {hz.map((f, i) => (
          <div className="rack" key={f}>
            <span>{f} Hz</span>
            <input
              aria-label={f + " Hz"}
              type="range"
              min="-10"
              max="10"
              value={prefs.eq[i]}
              onChange={(e) =>
                change({
                  eq: prefs.eq.map((x, j) => (j === i ? +e.target.value : x)),
                })
              }
            />
            <span>{prefs.eq[i]} dB</span>
          </div>
        ))}
      </section>
      <div className="rack">
        <button
          aria-pressed={!!prefs.autoplay}
          onClick={() => change({ autoplay: !prefs.autoplay })}
        >
          Autoplay similar songs
        </button>
        <button
          aria-pressed={!!prefs.restore}
          onClick={() => change({ restore: !prefs.restore })}
        >
          Restore queue at launch
        </button>
      </div>
      {devices.length > 0 && (
        <div className="rack">
          Output
          <select
            aria-label="Audio output"
            value={prefs.output || ""}
            onChange={(e) => change({ output: e.target.value })}
          >
            <option value="">System default</option>
            {devices.map((d, i) => (
              <option key={d.deviceId} value={d.deviceId}>
                {d.label || "Speaker " + (i + 1)}
              </option>
            ))}
          </select>
        </div>
      )}
      <h3>Personalize</h3>
      <section>
        <div className="rack">
          {["", "#9157de", "#0b9a79", "#417ee4", "#dd7615"].map((c, i) => (
            <button
              key={c}
              className="swatch"
              aria-label={"Accent " + (i + 1)}
              style={{ background: c || "#ed3457" }}
              onClick={() => change({ color: c })}
            >
              {prefs.color === c ? "✓" : ""}
            </button>
          ))}
          <button
            aria-pressed={prefs.still}
            onClick={() => change({ still: !prefs.still })}
          >
            Reduce motion
          </button>
        </div>
        <div className="rack">
          <span>Lyric size</span>
          <input
            type="range"
            aria-label="Lyric size"
            min="75"
            max="135"
            step="5"
            value={prefs.size}
            onChange={(e) => change({ size: +e.target.value })}
          />
          {prefs.size}%
        </div>
        <div className="rack">
          Sleep timer{" "}
          {deadline ? (
            <button onClick={() => sleep(0)}>
              Cancel · {new Date(deadline).toLocaleTimeString()}
            </button>
          ) : (
            [15, 30, 60].map((m) => (
              <button key={m} onClick={() => sleep(Date.now() + m * 60000)}>
                {m} min
              </button>
            ))
          )}
        </div>
      </section>
      <h3>Playback details</h3>
      <section>
        {track?.name} ·{" "}
        {audio.current?.duration
          ? Math.round(audio.current.duration) + " s"
          : "Idle"}{" "}
        · {window.desktop ? "WebM" : "M4A"} ·{" "}
        {audio.current?.buffered.length
          ? Math.round(
              audio.current.buffered.end(audio.current.buffered.length - 1),
            ) + " s buffered"
          : "No buffer"}
        <p>
          Space · Play / pause　 ← → · Seek 5s　 Shift + ← → · Skip　 / · Search
        </p>
      </section>
      <h3>Key bindings</h3>
      <section className="rack">
        {["Lyrics", "Queue", "Mute"].map((k, i) => (
          <button
            key={k}
            title="Focus and press a letter"
            onKeyDown={(e) => {
              const key = e.key.toLowerCase();
              if (!/^[a-z]$/.test(key) || e.ctrlKey || e.metaKey || e.altKey)
                return;
              e.preventDefault();
              e.stopPropagation();
              const keys = [...(prefs.keys || "lqm")],
                old = keys.indexOf(key);
              if (old >= 0) keys[old] = keys[i];
              keys[i] = key;
              change({ keys: keys.join("") });
            }}
          >
            {k} · {(prefs.keys || "lqm")[i].toUpperCase()}
          </button>
        ))}
        <button onClick={() => change({ keys: "lqm" })}>Reset</button>
        <small>Focus an action and press a letter.</small>
      </section>
      {window.desktop && (
        <>
          <h3>Discord Rich Presence</h3>
          <section>
            <p>
              Share the current online song and artist with Discord while
              playing. Requires the Discord desktop app and your Discord
              application ID.
            </p>
            <div className="rack">
              <input
                aria-label="Discord application ID"
                placeholder="Application ID"
                value={client}
                onChange={(e) => enter(e.target.value)}
              />
              <button
                disabled={!discord && !/^[0-9]{16,22}$/.test(client)}
                onClick={() => connect(discord ? "" : client)}
              >
                {discord ? "Disable sharing" : "Enable sharing"}
              </button>
            </div>
          </section>
        </>
      )}
      <h3>Storage & updates</h3>
      <section className="rack">
        {storage && (
          <span>
            {storage.songs} cached · {(storage.bytes / 1048576).toFixed(1)} MB
          </span>
        )}
        <button
          onClick={async () => {
            try {
              const r = await fetch(
                "/api/storage/clear?keep=" + (track?.id || ""),
                { method: "POST" },
              );
              if (!r.ok) throw Error();
              stats(await r.json());
              toast("Cleared inactive audio");
            } catch {
              toast("Cache unavailable");
            }
          }}
        >
          Clear inactive audio
        </button>
        {window.desktop && (
          <button
            onClick={async () => {
              if (version) return window.desktop.release();
              try {
                const latest = (await (await fetch("/api/version")).json())
                  .version;
                if (!latest) throw Error();
                update(
                  "Installed " +
                    (await window.desktop.version()) +
                    " · Open release " +
                    latest,
                );
              } catch {
                toast("Update check unavailable");
              }
            }}
          >
            {version || "Check for updates"}
          </button>
        )}
      </section>
    </div>
  );
}
