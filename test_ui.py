from playwright.sync_api import sync_playwright

with sync_playwright() as pw:
    b = pw.chromium.launch(channel="msedge", headless=True)
    p = b.new_page(viewport={"width": 1440, "height": 920})
    p.on("pageerror", lambda e: print(e))
    p.goto("http://127.0.0.1:8787")
    p.wait_for_selector(".hero", timeout=12000)
    p.wait_for_timeout(1600)
    p.screenshot(path="desktop.png")
    p.set_viewport_size({"width": 390, "height": 844})
    p.wait_for_timeout(400)
    p.screenshot(path="mobile.png")
    p.set_viewport_size({"width": 1440, "height": 920})

    def click(label):
        p.locator('[aria-label="' + label + '"]').first.click(timeout=5000)

    click("Play song")
    p.wait_for_function(
        'document.querySelector("audio").currentTime>0.5', timeout=150000
    )
    print(
        p.evaluate('document.querySelector("audio").currentTime'),
        p.locator(".toast").all_text_contents(),
    )
    click("Lyrics")
    p.wait_for_selector(".lines button", timeout=30000)
    print(p.locator(".lines button").count())
    p.locator(".lines button").nth(3).click(timeout=4000)
    p.wait_for_timeout(1200)
    print(
        p.evaluate('document.querySelector("audio").currentTime'),
        p.locator(".current .sung").count(),
    )
    click("Close")
    click("Pause")
    p.get_by_text("View artist").click()
    p.wait_for_selector(".profile")
    p.get_by_text("Follow", exact=True).click()
    p.get_by_text("More songs").click()
    assert p.locator(".row").count() > 5
    p.get_by_text("Show less").click()
    p.wait_for_timeout(1000)
    p.screenshot(path="artist.png")
    p.locator(".album.art,.album .art").first.click(timeout=4000)
    p.wait_for_selector(".profile.album")
    print("album", p.locator(".row").count())

    click("Like")
    p.get_by_text("Liked Songs", exact=True).first.click()
    p.wait_for_selector(".row")
    p.reload()
    p.wait_for_selector(".row")
    print("persisted", p.locator(".row .title").first.inner_text())
    p.get_by_text("Artists", exact=True).first.click()
    p.wait_for_selector(".artist")
    p.locator("form input").fill("Sade")
    p.keyboard.press("Enter")
    p.wait_for_selector(".row")
    print("search", p.locator(".row .title").first.inner_text())
    p.locator(".row button[aria-label^='Options']").first.click()

    p.get_by_text("New playlist").click()
    p.get_by_placeholder("Playlist name").fill("Test list")
    p.get_by_text("Create", exact=True).click()
    p.reload()
    p.get_by_text("Test list", exact=True).click()
    print("playlist", p.locator(".row .title").first.inner_text())
    assert p.locator(".row").count() == 1
