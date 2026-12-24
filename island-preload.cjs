const { ipcRenderer } = require("electron");
window.addEventListener("DOMContentLoaded", () => {
  const title = document.querySelector("strong"),
    artist = document.querySelector("small"),
    cover = document.querySelector("img"),
    toggle = document.querySelector("#toggle"),
    range = document.querySelector("input");
  const send = (action, value) =>
    ipcRenderer.send("island:control", action, value);
  const clock = (t) =>
    Math.floor(t / 60) + ":" + String(Math.floor(t % 60)).padStart(2, "0");
  let current,
    dragging = false,
    volumeUntil = 0,
    timeout,
    delta = 0;
  function paint() {
    if (!current) return;
    const { artist: name, busy, time, duration, vol } = current;
    const position = dragging ? (duration * range.valueAsNumber) / 1000 : time;
    const stamp = clock(position) + " / " + clock(duration);
    artist.textContent =
      Date.now() < volumeUntil
        ? "Volume · " + Math.round(vol * 100) + "%"
        : busy
          ? "Loading…"
          : duration && (dragging || range.matches(":hover,:focus-visible"))
            ? stamp
            : name || "Stillwave";
    range.style.setProperty("--pos", range.valueAsNumber / 10 + "%");
    range.setAttribute("aria-valuetext", stamp);
  }
  for (const button of document.querySelectorAll("button"))
    button.onclick = () => send(button.id);
  document.addEventListener(
    "wheel",
    (e) => {
      if (!e.deltaY || e.ctrlKey) return;
      e.preventDefault();
      delta += e.deltaY;
      if (Math.abs(delta) < 30) return;
      volumeUntil = Date.now() + 1150;
      clearTimeout(timeout);
      timeout = setTimeout(paint, 1200);
      send(delta < 0 ? "louder" : "quieter");
      delta = 0;
    },
    { passive: false },
  );
  range.oninput = () => {
    dragging = true;
    paint();
  };
  range.onchange = () => {
    dragging = false;
    send("seek", range.valueAsNumber / 1000);
  };
  range.onpointercancel = () => {
    dragging = false;
  };
  range.onmouseenter =
    range.onmouseleave =
    range.onfocus =
    range.onblur =
      paint;
  cover.onerror = () => (cover.hidden = true);
  cover.onload = () => (cover.hidden = false);
  ipcRenderer.on("island:render", (_, s) => {
    if (!current || current.title !== s.title || !s.duration) dragging = false;
    const url = /^https:\/\//.test(s.img) ? s.img : "";
    if (url !== (cover.getAttribute("src") || "")) {
      cover.hidden = true;
      if (url) cover.src = url;
      else cover.removeAttribute("src");
    }
    current = s;
    title.textContent = s.title || "Stillwave";
    range.disabled = !s.duration || s.busy;
    if (!dragging)
      range.value = s.duration ? Math.round((s.time / s.duration) * 1000) : 0;
    paint();
    document.body.classList.toggle("playing", s.playing);
    toggle.setAttribute(
      "aria-label",
      s.busy ? "Cancel loading" : s.playing ? "Pause" : "Play",
    );
    document
      .querySelector("#symbol")
      .setAttribute("href", s.busy ? "#stop" : s.playing ? "#pause" : "#play");
    for (const button of document.querySelectorAll("button:not(#restore)"))
      button.disabled = !s.title;
  });
});
