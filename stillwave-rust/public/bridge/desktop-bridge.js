(function () {
  const T = window.__TAURI__;
  if (!T || window.desktop) return;
  const invoke = T.core.invoke;
  // WebView2 visibility does not reliably reflect Windows minimization.
  // Subscribe once for the lifetime of this WebView.
  let controlsVisible = false;
  T.event.listen("island-visible", ({ payload }) => {
    controlsVisible = payload === true;
    if (controlsVisible) window.dispatchEvent(new Event("island-ready"));
  }).catch(() => { controlsVisible = true; });
  window.desktop = {
    islandVisible: () => controlsVisible,
    version: () => invoke("app_version"),
    openTrack: (id) => invoke("open_track", { id }),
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
