(function () {
  const T = window.__TAURI__;
  if (!T || window.desktop) return;
  const invoke = T.core.invoke;
  window.desktop = {
    version: () => invoke("app_version"),
    release: () => invoke("open_release"),
    mini: (on) => invoke("set_mini", { on: !!on }),
    updateIsland: (payload) => invoke("update_island", { payload: payload || {} }),
    onIsland: (fn) => {
      let unlisten = null;
      let stopped = false;
      T.event
        .listen("island-action", (e) => {
          try {
            fn(e.payload.action, e.payload.value);
          } catch {}
        })
        .then((u) => {
          if (stopped) u();
          else unlisten = u;
        });
      return () => {
        stopped = true;
        if (unlisten) unlisten();
      };
    },
  };
})();
