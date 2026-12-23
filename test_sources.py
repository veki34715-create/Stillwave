from playwright.sync_api import sync_playwright

with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="msedge", headless=True)
    p = browser.new_page(viewport={"width": 1360, "height": 885})
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.set_default_timeout(12000)
    p.goto("http://127.0.0.1:8787")
    p.wait_for_selector(".hero", timeout=60000)

    def label(name):
        p.get_by_label(name, exact=True).first.click()

    label("Play song")
    p.wait_for_function(
        "document.querySelector('audio').currentTime>0.1", timeout=80000
    )
    label("Lyrics")
    p.wait_for_function(
        "document.querySelectorAll('.lyricbar select option').length>=7", timeout=40000
    )
    sel = p.get_by_label("Lyrics source")
    print(sel.locator("option").all_text_contents())
    for source in ["Better Lyrics", "QQ Music", "YouTube Music", "NetEase", "KuGou"]:
        sel.select_option(source)
        assert p.locator(".lines button").count() > 30
    p.locator(".lyricRow button").nth(20).click()
    label("Save this moment")
    label("Set loop start")
    p.wait_for_timeout(900)
    label("Set loop end")
    p.wait_for_timeout(1300)
    label("Clear loop")
    label("Close")
    p.get_by_text("Saved moments", exact=True).first.click()
    p.locator(".moment .title").click()
    p.wait_for_function("document.querySelector('audio').currentTime>3")
    assert not errors, errors
    print("PASS provider switching, loop controls and saved moment")
    browser.close()
