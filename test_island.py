"""Windows packaged app smoke test. Uses an isolated profile and silent WAVs."""

import ctypes
import io
import os
import subprocess
import sys
import tempfile
import time
import wave
from pathlib import Path

from playwright.sync_api import Error, sync_playwright

user = ctypes.windll.user32
exe = Path(
    sys.argv[1] if len(sys.argv) > 1 else "release/win-unpacked/Stillwave.exe"
).resolve()
with (
    tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile,
    sync_playwright() as pw,
):
    proc = subprocess.Popen(
        [
            exe,
            *(["."] if exe.name.lower() == "electron.exe" else []),
            "--remote-debugging-port=9389",
            "--mute-audio",
            f"--user-data-dir={profile}",
        ],
        env={**os.environ, "STILLWAVE_TEST_PROFILE": "1"},
        stderr=subprocess.DEVNULL,
    )
    try:
        for i in range(60):
            try:
                browser = pw.chromium.connect_over_cdp(
                    "http://127.0.0.1:9389", timeout=1500
                )
                break
            except Error:
                time.sleep(0.3)
        ctx = browser.contexts[0]
        page = ctx.pages[0] if ctx.pages else ctx.wait_for_event("page")
        page.set_default_timeout(10000)
        page.get_by_text("On this device", exact=True).first.click()
        buf = io.BytesIO()
        with wave.open(buf, "wb") as audio:
            audio.setparams((1, 2, 16000, 0, "NONE", ""))
            audio.writeframes(bytes(32000 * 60))
        page.locator("main input[type=file]").set_input_files(
            [
                {"name": n + ".wav", "mimeType": "audio/wav", "buffer": buf.getvalue()}
                for n in ("Northern Lights", "Midnight Drive")
            ]
        )
        rows = page.locator("main .row .title")
        rows.nth(1).wait_for()
        first, second = rows.all_inner_texts()[:2]
        rows.first.click()
        page.get_by_label("Pause", exact=True).first.wait_for()

        def handle(title):
            h = 0
            while True:
                h = user.FindWindowExW(0, h, "Chrome_WidgetWin_1", title)
                assert h, title
                pid = ctypes.c_ulong()
                user.GetWindowThreadProcessId(h, ctypes.byref(pid))
                if pid.value == proc.pid:
                    return h

        main = handle(page.title())
        with ctx.expect_page(timeout=8000) as ev:
            user.ShowWindow(main, 6)
        widget = ev.value
        widget.set_default_timeout(5000)
        widget.get_by_text(first, exact=True).wait_for()
        widget.wait_for_timeout(300)
        for _ in range(30):
            h = handle(widget.title())
            if user.IsWindowVisible(h):
                break
            widget.wait_for_timeout(100)
        assert user.IsWindowVisible(h)
        slider = widget.get_by_role("slider", name="Seek")
        slider.click()
        widget.wait_for_timeout(350)
        assert 27 < page.locator("audio").evaluate("a=>a.currentTime") < 33
        widget.get_by_label("Restore Stillwave").hover()
        widget.mouse.wheel(0, -100)
        widget.wait_for_timeout(450)
        assert abs(page.locator("audio").evaluate("a=>a.volume") - 0.77) < 0.001
        widget.wait_for_timeout(900)
        widget.mouse.move(1, 1)
        widget.wait_for_timeout(200)
        widget.screenshot(path="release/island-preview.png", omit_background=True)
        for label, target in [
            ("Pause", "Play"),
            ("Play", "Pause"),
            ("Next track", second),
            ("Previous track", first),
        ]:
            widget.get_by_label(label, exact=True).click()
            if target in ("Play", "Pause"):
                widget.get_by_label(target, exact=True).wait_for()
                assert page.locator("audio").evaluate("a=>a.paused") == (
                    target == "Play"
                )
            else:
                widget.get_by_text(target, exact=True).wait_for()
                widget.get_by_label("Pause", exact=True).wait_for()
        print("Playback OK")
        x, y = widget.evaluate("[screenX,screenY]")
        hit = user.SendMessageW(h, 0x84, 0, ((y + 30) << 16) | (x + 100))
        assert hit == 2, hit
        assert user.SetWindowPos(h, 0, x + 40, y + 54, 0, 0, 0x15)
        widget.wait_for_timeout(500)
        print("Moved", widget.evaluate("[screenX,screenY]"))
        user.ShowWindow(main, 9)
        page.wait_for_timeout(300)
        assert not user.IsWindowVisible(h)
        user.ShowWindow(main, 6)
        page.wait_for_timeout(350)
        assert user.IsWindowVisible(h)
        assert widget.evaluate("[screenX,screenY]") == [x + 40, y + 54], (
            widget.evaluate("[screenX,screenY]")
        )
        widget.get_by_label("Restore Stillwave").click()
        page.wait_for_timeout(400)
        assert not user.IsWindowVisible(h)
        print("Seek, scroll volume and artwork restore OK")
        page.get_by_label("Queue", exact=True).click()
        stop = page.get_by_role("button", name="Stop after song")
        stop.click()
        assert stop.get_attribute("aria-pressed") == "true"
        assert page.get_by_role("button", name="Save as playlist").is_disabled()
        page.locator("audio").evaluate("a=>a.currentTime=a.duration-0.3")
        page.wait_for_timeout(1200)
        assert page.locator("audio").evaluate("a=>a.ended&&a.paused")
        assert stop.get_attribute("aria-pressed") == "false"
        page.get_by_label("Close", exact=True).first.click()
        print("Stop after song and local playlist exclusion OK")
        page.get_by_text("Settings", exact=True).first.click()
        pref = page.get_by_role("switch", name="Floating player", exact=False)
        pref.click()
        page.reload()
        page.get_by_text("Settings", exact=True).first.click()
        assert pref.get_attribute("aria-checked") == "false"
        user.ShowWindow(main, 6)
        page.wait_for_timeout(450)
        assert not user.IsWindowVisible(h)
        user.ShowWindow(main, 9)
        pref.click()
        user.ShowWindow(main, 6)
        page.wait_for_timeout(450)
        assert user.IsWindowVisible(h)
        print("Restore, disable, reload and re-enable OK")
        if "--renderer-recovery" in sys.argv:
            user.ShowWindow(main, 9)
            page.wait_for_timeout(300)
            session = ctx.new_cdp_session(page)
            try:
                session.send("Page.crash")
            except Error:
                pass
            # Playwright marks the crashed Page object as unusable. Reconnect
            # to the same browser and verify the replacement document.
            time.sleep(2)
            fresh = pw.chromium.connect_over_cdp("http://127.0.0.1:9389")
            recovered = next(
                p
                for p in fresh.contexts[0].pages
                if p.url.startswith("http://127.0.0.1:48724")
            )
            recovered.set_default_timeout(10000)
            recovered.get_by_text("Settings", exact=True).first.click()
            assert recovered.get_by_role(
                "switch", name="Floating player", exact=False
            ).is_visible()
            assert recovered.locator("audio").count() == 1
            print("Renderer recovery OK")
    finally:
        if "main" in locals():
            user.PostMessageW(main, 0x10, 0, 0)
        try:
            proc.wait(timeout=4)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/pid", str(proc.pid), "/t", "/f"], check=False)
