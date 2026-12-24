const { app, BrowserWindow, dialog, session, Menu } = require("electron");
const path = require("node:path");
const fs = require("node:fs");
const { spawn, execFileSync } = require("node:child_process");
const { randomUUID } = require("node:crypto");
const port = process.env.STILLWAVE_TEST_PROFILE === "1" ? "48724" : "48723";
const origin = "http://127.0.0.1:" + port;
const key = randomUUID();
let child,
  win,
  closing = false;
if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on("second-instance", () => {
    if (win) {
      win.restore();
      win.focus();
    }
  });
  app.on("before-quit", () => {
    closing = true;
    if (child?.pid && child.exitCode === null) {
      try {
        execFileSync(
          path.join(process.env.SystemRoot, "System32", "taskkill.exe"),
          ["/pid", String(child.pid), "/t", "/f"],
          { windowsHide: true },
        );
      } catch {
        child.kill();
      }
    }
  });
  app.on("window-all-closed", () => app.quit());
  app
    .whenReady()
    .then(async () => {
      Menu.setApplicationMenu(null);
      const root = app.isPackaged ? process.resourcesPath : __dirname;
      const runtime = path.join(root, "runtime");
      const data = app.getPath("userData");
      const log = fs.openSync(path.join(data, "service.log"), "w");
      child = spawn(
        path.join(runtime, "python.exe"),
        [
          "-B",
          "-m",
          "uvicorn",
          "server:app",
          "--host",
          "127.0.0.1",
          "--port",
          port,
          "--no-access-log",
        ],
        {
          cwd: runtime,
          windowsHide: true,
          stdio: ["ignore", log, log],
          env: {
            ...process.env,
            PATH: runtime + path.delimiter + process.env.PATH,
            STILLWAVE_KEY: key,
            STILLWAVE_CACHE: path.join(data, "music-cache"),
          },
        },
      );
      fs.closeSync(log);
      function fail(err) {
        if (closing) return;
        closing = true;
        dialog.showErrorBox(
          "Stillwave couldn't start",
          String(err) + "\nSee " + path.join(data, "service.log"),
        );
        app.quit();
      }
      child.on("error", fail);
      child.on("exit", () =>
        fail("The music service stopped. Check that port 48723 is available."),
      );
      const ses = session.defaultSession;
      ses.setPermissionRequestHandler((wc, permission, cb) => cb(false));
      ses.webRequest.onBeforeSendHeaders(
        { urls: [origin + "/*"] },
        (details, cb) => {
          details.requestHeaders["X-Stillwave"] = key;
          cb({ requestHeaders: details.requestHeaders });
        },
      );
      for (let i = 0; i < 200; i++) {
        if (closing) return;
        try {
          const r = await fetch(origin, {
            headers: { "X-Stillwave": key },
            signal: AbortSignal.timeout(600),
          });
          if (r.ok && r.headers.get("X-Stillwave-Ready") === key) break;
        } catch {}
        if (i === 199)
          return fail("Timed out waiting for the local music service.");
        await new Promise((resolve) => setTimeout(resolve, 200));
      }
      win = new BrowserWindow({
        width: 1360,
        height: 890,
        minWidth: 780,
        minHeight: 580,
        title: "Stillwave",
        backgroundColor: "#fafafa",
        webPreferences: {
          preload: path.join(__dirname, "preload.cjs"),
          sandbox: true,
          contextIsolation: true,
          nodeIntegration: false,
          backgroundThrottling: false,
        },
      });
      win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
      win.webContents.on("will-navigate", (e, url) => {
        if (new URL(url).origin !== origin) e.preventDefault();
      });
      const { ipcMain, shell } = require("electron");
      let bounds, maximized;
      ipcMain.handle("mini", (event, on) => {
        if (event.sender !== win.webContents) return;
        if (on && !bounds) {
          maximized = win.isMaximized();
          if (maximized) win.unmaximize();
          bounds = win.getBounds();
          win.setMinimumSize(360, 200);
          win.setSize(480, 260);
          win.setAlwaysOnTop(true);
        } else if (!on && bounds) {
          win.setAlwaysOnTop(false);
          win.setMinimumSize(780, 580);
          win.setBounds(bounds);
          bounds = null;
          if (maximized) win.maximize();
        }
      });
      ipcMain.handle("version", () => app.getVersion());
      ipcMain.handle("release", () =>
        shell.openExternal(
          "https://github.com/veki34715-create/Stillwave/releases/latest",
        ),
      );
      require("./island.cjs")(win, data);
      // Recover a lost renderer once. Never loop on a persistent startup failure.
      let lastRecovery = 0;
      win.webContents.on("render-process-gone", async (_, details) => {
        if (closing || win.isDestroyed() || details.reason === "clean-exit")
          return;
        const now = Date.now();
        if (now - lastRecovery < 60000) {
          const { response } = await dialog.showMessageBox({
            type: "warning",
            message: "Stillwave stopped responding twice.",
            detail: "Reopen the player at Home or close Stillwave.",
            buttons: ["Reopen", "Quit"],
            cancelId: 1,
          });
          if (closing || win.isDestroyed()) return;
          if (response === 1) return app.quit();
        }
        lastRecovery = Date.now();
        if (win.isMinimized()) win.restore();
        win.setAlwaysOnTop(false);
        win.setMinimumSize(780, 580);
        if (bounds) {
          win.setBounds(bounds);
          bounds = null;
          if (maximized) win.maximize();
        }
        win.loadURL(origin).catch((err) => {
          if (!closing && !win.isDestroyed() && err.code !== "ERR_ABORTED")
            fail(err);
        });
      });
      await win.loadURL(origin);
    })
    .catch((err) => {
      dialog.showErrorBox("Stillwave", err.message);
      app.quit();
    });
}
