(function () {
  const T = window.__TAURI__;
  if (!T || window.island) return;
  const invoke = T.core.invoke;
  let bound = false;
  window.island = {
    onRender(fn) {
      if (bound) return;
      bound = true;
      T.event.listen("island-render", (e) => {
        try {
          fn(e.payload);
        } catch {}
      });
    },
    control(action, value) {
      return invoke("island_control", {
        action,
        value: typeof value === "number" ? value : null,
      });
    },
  };
})();
