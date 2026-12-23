import io
import wave
from playwright.sync_api import sync_playwright

with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="msedge", headless=True)
    page = browser.new_page(viewport={"width": 1280, "height": 850})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto("http://127.0.0.1:8787")
    page.wait_for_selector(".hero", timeout=60000)

    def click(text):
        page.get_by_text(text, exact=True).first.click(timeout=5500)

    def label(name):
        page.get_by_label(name, exact=True).first.click(timeout=5500)

    click("Friends")
    page.get_by_text("Sign in under Settings", exact=False).wait_for(timeout=4000)
    label("Close")
    click("Sound & settings")
    page.get_by_label("Equalizer preset").select_option("Vocal")
    label("Accent 2")
    click("Autoplay similar songs")
    page.screenshot(path="sound.png")
    label("Close")
    click("On this device")
    buffer = io.BytesIO()
    with wave.open(buffer, "wb") as w:
        w.setparams((1, 2, 16000, 0, "NONE", ""))
        w.writeframes(bytes(32000 * 30))
    page.locator("main input[type=file]").set_input_files(
        {"name": "Test.wav", "mimeType": "audio/wav", "buffer": buffer.getvalue()}
    )
    page.locator(".row .title").first.click(timeout=5000)
    page.wait_for_function(
        "document.querySelector('audio').currentTime>0.1", timeout=6000
    )
    label("Lyrics")
    page.locator(".lyricbar input").set_input_files(
        {
            "name": "song.lrc",
            "mimeType": "text/plain",
            "buffer": b"[00:02.00]<00:02.00>Hello <00:02.51>world<00:03.40>\n[00:05.00]Test",
        }
    )
    click("Times")
    page.locator(".lines button").nth(1).click(timeout=5000)
    assert page.locator("audio").evaluate("a=>a.currentTime") >= 2.50
    label("Close")
    label("Queue")
    assert page.locator(".panel .row").count() == 1
    label("Close")
    page.reload()
    page.wait_for_selector(".row .title", timeout=7000)
    click("Home")
    page.locator("article.song").nth(1).locator(".art").click(timeout=20000)
    label("Lyrics")
    page.get_by_text("Timed words", exact=True).wait_for(timeout=80000)
    assert page.locator(".lyricRow button").count() > 100
    assert not page.locator(".subtitle").first.inner_text()
    page.get_by_label("Secondary lyrics").select_option("Translation", timeout=3000)
    assert page.locator(".subtitle").first.inner_text()
    page.get_by_label("Secondary lyrics").select_option("Original")
    page.locator(".lyricRow").nth(4).locator("button").first.click()
    page.wait_for_timeout(600)
    page.screenshot(path="timed.png")
    print("AMLL", page.locator(".lyricRow button").count(), "words")
    assert not errors, errors
    browser.close()
