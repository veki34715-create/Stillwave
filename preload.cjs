const { contextBridge, ipcRenderer } = require("electron");
contextBridge.exposeInMainWorld("desktop", {
  updateIsland: (state) => ipcRenderer.send("island:state", state),
  onIsland: (fn) => {
    const handler = (_, action, value) => fn(action, value);
    ipcRenderer.on("island:action", handler);
    return () => ipcRenderer.removeListener("island:action", handler);
  },
  mini: (enabled) => ipcRenderer.invoke("mini", !!enabled),
  release: () => ipcRenderer.invoke("release"),
  version: () => ipcRenderer.invoke("version"),
});
