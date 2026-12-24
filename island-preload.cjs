const { ipcRenderer } = require("electron");
window.addEventListener("DOMContentLoaded", () => {
  const title = document.querySelector("strong"),
    artist = document.querySelector("small"),
    cover = document.querySelector("img"),
    toggle = document.querySelector("#toggle");
  for (const button of document.querySelectorAll("button"))
    button.onclick = () => ipcRenderer.send("island:control", button.id);
  cover.onerror = () => (cover.hidden = true);
  cover.onload = () => (cover.hidden = false);
  ipcRenderer.on("island:render", (_, s) => {
    title.textContent = s.title || "Stillwave";
    artist.textContent = s.busy ? "Loading…" : s.artist || "Stillwave";
    const url = /^https:\/\//.test(s.img) ? s.img : "";
    if (cover.getAttribute("src") !== url) {
      cover.hidden = true;
      if (url) cover.src = url;
      else cover.removeAttribute("src");
    }
    document.body.classList.toggle("playing", s.playing);
    toggle.setAttribute(
      "aria-label",
      s.busy ? "Cancel loading" : s.playing ? "Pause" : "Play",
    );
    document
      .querySelector("#symbol")
      .setAttribute("href", s.busy ? "#stop" : s.playing ? "#pause" : "#play");
    for (const button of document.querySelectorAll("button"))
      button.disabled = !s.title;
  });
});
