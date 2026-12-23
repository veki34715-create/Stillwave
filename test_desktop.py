from pathlib import Path
import subprocess, time, sys, os
from playwright.sync_api import sync_playwright

root = Path(__file__).parent.resolve()
exe = (
    Path(sys.argv[1]).resolve()
    if len(sys.argv) > 1
    else root / "release/win-unpacked/Stillwave.exe"
)
env = {
    **os.environ,
    "STILLWAVE_TEST_PROFILE": "1",
    "PATH": r"C:\Windows\System32;C:\Windows",
}
with sync_playwright() as pw:
    with open("preview.log", "w") as log:
        proc = subprocess.Popen(
            [
                exe,
                "--remote-debugging-port=9387",
                "--mute-audio",
                f"--user-data-dir={root / 'preview-data'}",
            ],
            cwd=exe.parent,
            env=env,
            stdout=log,
            stderr=log,
        )
        try:
            for i in range(60):
                try:
                    b = pw.chromium.connect_over_cdp(
                        "http://127.0.0.1:9387", timeout=1200
                    )
                    break
                except Exception:
                    time.sleep(0.5)
            else:
                raise RuntimeError("No desktop response")
            ctx = b.contexts[0]
            p = ctx.pages[0] if ctx.pages else ctx.wait_for_event("page", timeout=45000)
            p.wait_for_selector(".hero", timeout=65000)
            print("Loaded", p.title(), p.locator(".art").count(), flush=True)
            p.on("pageerror", lambda e: print(e))
            p.locator(".signin").click()
            p.get_by_label("Username").wait_for()
            p.locator('[aria-label="Close"]').click()
            time.sleep(11)
            start = time.monotonic()
            p.locator('[aria-label="Play song"]').click()
            p.wait_for_selector('[aria-label="Pause"]', timeout=150000)
            print("Click to playing", time.monotonic() - start, flush=True)
            time.sleep(2)
            assert p.locator("audio").evaluate("a=>a.currentTime") > 0
            print("Playing", p.locator(".now .title").inner_text(), flush=True)
            p.locator('[aria-label="Lyrics"]').click()
            p.wait_for_selector(".lines button", timeout=30000)
            p.wait_for_selector(".sung", timeout=160000)
            p.get_by_label("Mini player", exact=True).click()
            p.get_by_label("Restore player", exact=True).wait_for(timeout=5000)
            assert p.evaluate("innerWidth") <= 500
            p.screenshot(path="overlay.png")
            p.get_by_label("Restore player", exact=True).click()
            p.locator('[aria-label="Lyrics"]').click()
            p.get_by_text("Times", exact=True).click()
            p.wait_for_selector(".stamped small")
            p.locator(".lyricRow").nth(4).locator("button").nth(2).click()
            time.sleep(0.25)
            assert p.locator("audio").evaluate("a=>a.currentTime") > 10
            print("Word sync", p.locator(".lines button").count(), flush=True)
            p.locator('[aria-label="Close"]').click()
            p.locator("audio").evaluate("a=>a.currentTime=a.duration-0.7")
            p.locator(".now .title", has_text="BIRDS").wait_for(timeout=15000)
            p.wait_for_selector('[aria-label="Pause"]', timeout=90000)
            time.sleep(1)
            assert p.locator("audio").evaluate("a=>a.currentTime") > 0
            print(
                "Automatic transition",
                p.locator(".now .title").inner_text(),
                flush=True,
            )
            p.get_by_text("Import playlist", exact=True).click()
            p.get_by_label("Playlist link").fill(
                "https://soundcloud.com/the-concept-band/sets/the-royal-concept-ep"
            )
            p.get_by_text("Find songs").click()
            p.wait_for_selector(".match>button", timeout=45000)
            print("Import rows", p.locator(".match").count(), flush=True)
            p.close()
            proc.wait(timeout=12)
        finally:
            if proc.poll() is None:
                subprocess.run(["taskkill", "/pid", str(proc.pid), "/t", "/f"])
