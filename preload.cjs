const { contextBridge, ipcRenderer } = require("electron");
contextBridge.exposeInMainWorld("desktop", {
  mini: (enabled) => ipcRenderer.invoke("mini", !!enabled),
  release: () => ipcRenderer.invoke("release"),
  version: () => ipcRenderer.invoke("version"),
});
