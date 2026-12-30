"""Windows isolated release benchmark. Requires playwright and psutil."""

import ctypes
import hashlib
import io
import json
import os
import re
import socket
import statistics
import sys
import tempfile
import time
import wave
from pathlib import Path

import psutil
from playwright.sync_api import Error, sync_playwright

root = Path(__file__).parent.resolve()
exe = Path(sys.argv[1]).resolve()
if any(p.name().lower() == "stillwave.exe" for p in psutil.process_iter()):
    raise SystemExit("Close Stillwave before running this test")


def sample(label):
    time.sleep(3)
    vals = []
    for i in range(5):
        row = []
        for p in [proc, *proc.children(recursive=True)]:
            try:
                row.append(round(p.memory_full_info().uss / 1e6, 1))
            except psutil.NoSuchProcess:
                pass
        vals.append(sum(row))
        time.sleep(0.25)
    print(
        label,
        "median private MB",
        round(statistics.median(vals), 1),
        "last breakdown (host first)",
        row,
        flush=True,
    )


with (
    tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder,
    sync_playwright() as pw,
):
    d = Path(folder)
    src = (root / "src-tauri/src/server.rs").read_text(encoding="utf-8")
    for group, kind in [("NAMES", "artists"), ("PICKS", "songs")]:
        for i, q in enumerate(
            re.findall(
                r'"([^"]+)"',
                src.split("const " + group + ":")[1].split("= [")[1].split("];")[0],
            )
        ):
            k = hashlib.sha256(("search\0" + q + "\0" + kind).encode()).hexdigest()
            (d / (k + ".json")).write_text(
                json.dumps(
                    [
                        {
                            "id": f"test{i:07}",
                            "name": f"Demo {i}",
                            "artists": [{"name": "Artist"}],
                            "img": "/cover.svg",
                        }
                    ]
                )
            )
    (d / "disabled.exe").touch()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(
        os.environ,
        WEBVIEW2_USER_DATA_FOLDER=str(d / "shared"),
        STILLWAVE_TEST_PROFILE="1",
        STILLWAVE_DATA=folder,
        STILLWAVE_CACHE=folder,
        STILLWAVE_YTDLP=str(d / "disabled.exe"),
        STILLWAVE_WEBVIEW_DATA=str(d / "web"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port}",
    )
    proc = psutil.Popen([str(exe)], cwd=folder, env=env)
    try:
        for i in range(30):
            try:
                b = pw.chromium.connect_over_cdp(
                    f"http://127.0.0.1:{port}", timeout=1500
                )
                break
            except Error:
                time.sleep(0.4)
        else:
            raise RuntimeError("no test webview")
        c = b.contexts[0]
        p = c.pages[0] if c.pages else c.wait_for_event("page", timeout=6000)
        p.set_default_timeout(8000)
        p.wait_for_timeout(2000)
        p.locator(".hero").wait_for()
        sample("home")
        p.evaluate(
            """localStorage.setItem("liked",JSON.stringify(Array.from({length:2000},(_,i)=>({id:"local-"+i,local:true,name:"Song "+i,artists:[{name:"Artist"}],img:"/cover.svg"}))))"""
        )
        p.reload()
        p.get_by_text("Liked Songs", exact=True).first.click()
        p.locator("main .row").first.wait_for()
        sample("2000 songs")
        p.locator("main").evaluate("a=>a.scrollTop=a.scrollHeight")
        p.get_by_text("Song 1999", exact=True).first.wait_for()
        print("mounted rows", p.locator("main .row").count())
        u = ctypes.windll.user32
        h = 0
        while True:
            h = u.FindWindowExW(0, h, None, "Stillwave")
            assert h
            pid = ctypes.c_ulong()
            u.GetWindowThreadProcessId(h, ctypes.byref(pid))
            if pid.value == proc.pid:
                break
        u.ShowWindow(h, 6)
        sample("minimized")
        u.ShowWindow(h, 9)
        p.wait_for_timeout(650)
        p.get_by_text("Song 1999", exact=True).first.wait_for()
        p.get_by_text("On this device", exact=True).first.click()

        buf = io.BytesIO()
        with wave.open(buf, "wb") as audio:
            audio.setparams((1, 2, 16000, 0, "NONE", ""))
            audio.writeframes(bytes(32000 * 60))
        p.locator("main input[type=file]").set_input_files(
            {"name": "silent.wav", "mimeType": "audio/wav", "buffer": buf.getvalue()}
        )
        p.locator("main .row .title").first.click()
        p.wait_for_timeout(1200)
        pos = p.locator("audio").evaluate("a=>a.currentTime")
        assert pos > 0
        u.ShowWindow(h, 6)
        sample("minimized local playback")
        assert p.locator("audio").evaluate("a=>a.currentTime") > pos + 2
        u.ShowWindow(h, 9)
        p.wait_for_timeout(700)
        p.locator("audio").evaluate("a=>a.pause()")
        print("Local playback OK")
        u.PostMessageW(h, 16, 0, 0)
        proc.wait(8)
    finally:
        if proc.is_running():
            for child in proc.children(recursive=True):
                try:
                    child.kill()
                except psutil.NoSuchProcess:
                    pass
            proc.kill()
