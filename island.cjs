const { BrowserWindow, ipcMain, screen } = require("electron");
const fs = require("node:fs");
const path = require("node:path");

module.exports = function attachIsland(main, data) {
  const file = path.join(data, "island-position.json");
  let island,
    ready = false,
    state,
    last;
  try {
    const p = JSON.parse(fs.readFileSync(file, "utf8"));
    if (Number.isInteger(p.x) && Number.isInteger(p.y)) last = p;
  } catch {}
  function place() {
    if (!island) return;
    const { width, height } = island.getBounds();
    const area = (
      last
        ? screen.getDisplayMatching({ ...last, width, height })
        : screen.getDisplayMatching(main.getNormalBounds())
    ).workArea;
    const x = last?.x ?? Math.round(area.x + (area.width - width) / 2);
    const y = last?.y ?? area.y + 14;
    island.setPosition(
      Math.max(area.x, Math.min(x, area.x + area.width - width)),
      Math.max(area.y, Math.min(y, area.y + area.height - height)),
    );
  }
  function remember() {
    const [x, y] = island.getPosition();
    last = { x, y };
    try {
      fs.writeFileSync(file, JSON.stringify(last));
    } catch {}
  }
  function sync() {
    if (!main.isMinimized() || !state?.enabled) {
      if (island?.isVisible()) island.hide();
      return;
    }
    if (!island) {
      island = new BrowserWindow({
        width: 402,
        height: 76,
        frame: false,
        transparent: true,
        backgroundColor: "#00000000",
        resizable: false,
        maximizable: false,
        minimizable: false,
        fullscreenable: false,
        alwaysOnTop: true,
        skipTaskbar: true,
        show: false,
        hasShadow: false,
        webPreferences: {
          preload: path.join(__dirname, "island-preload.cjs"),
          contextIsolation: true,
          sandbox: true,
          nodeIntegration: false,
        },
      });
      island.setMenu(null);
      island.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
      island.webContents.on("will-navigate", (e) => e.preventDefault());
      island.on("close", (e) => {
        if (!main.isDestroyed()) e.preventDefault();
      });
      island.on("moved", remember);
      island.once("ready-to-show", () => {
        ready = true;
        sync();
      });
      island.loadFile(path.join(__dirname, "island.html"));
    }
    if (!ready) return;
    island.webContents.send("island:render", state);
    if (!island.isVisible()) {
      place();
      island.showInactive();
    }
  }
  ipcMain.on("island:state", (e, value) => {
    if (e.sender !== main.webContents) return;
    state = value;
    sync();
  });
  ipcMain.on("island:control", (e, action, value) => {
    if (e.sender !== island?.webContents || !island.isVisible()) return;
    if (action === "restore") {
      main.restore();
      main.focus();
      return;
    }
    if (action === "seek") {
      if (!Number.isFinite(value) || value < 0 || value > 1) return;
    } else if (
      !["previous", "toggle", "next", "louder", "quieter"].includes(action)
    )
      return;
    main.webContents.send("island:action", action, value);
  });
  main.on("minimize", sync);
  main.on("restore", () => {
    if (island?.isVisible()) {
      remember();
      island.hide();
    }
  });
  screen.on("display-removed", place);
  screen.on("display-metrics-changed", place);
  main.once("closed", () => {
    screen.off("display-removed", place);
    screen.off("display-metrics-changed", place);
    if (island?.isVisible()) remember();
    island?.destroy();
  });
};
