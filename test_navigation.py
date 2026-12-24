"""Regression test for switching between incompatible catalog response shapes.
Run npm run build first. Uses only synthetic metadata and local assets.
"""

from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright

dist = Path(__file__).parent.resolve() / "dist"
origin = "http://127.0.0.1:8787"
artist = {"name": "Test Artist", "id": "abc", "img": "/cover.svg"}
song = {"name": "Signal", "id": "abc", "artists": [artist], "local": True}
album = {"name": "Test Album", "id": "xyz", "artists": [artist], "songs": [song]}
catalog = {"songs": [song], "artists": [artist], "albums": [album]}


def serve(route):
    url = urlparse(route.request.url)
    if url.hostname != "127.0.0.1":
        return route.abort()
    if url.path.startswith("/api/"):
        payload = {
            "/api/detail/album/xyz": album,
            "/api/detail/album/bad": {**album, "name": {"invalid": True}},
            "/api/detail/artist/abc": {**artist, **catalog},
            "/api/search": catalog,
            "/api/home": catalog,
        }.get(url.path, {})
        return route.fulfill(json=payload)
    asset = (dist / (url.path.lstrip("/") or "index.html")).resolve()
    if not asset.is_relative_to(dist) or not asset.is_file():
        return route.abort()
    return route.fulfill(path=asset)


with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="msedge", headless=True)
    p = browser.new_page()
    p.set_default_timeout(4000)
    p.route("**/*", serve)
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.goto(origin + "/#album/xyz")
    p.locator(".album h1").wait_for()
    p.locator(".album small button").first.click()
    p.wait_for_timeout(350)
    print("Album to artist", errors, "root children", p.locator("#root > *").count())
    assert not errors
    p.locator(".profile h1", has_text="Test Artist").wait_for()
    for _ in range(4):
        p.evaluate("location.hash='album/xyz'")
        p.locator(".album h1").wait_for()
        p.evaluate("location.hash='search/Signal'")
        p.get_by_text("Results for", exact=False).first.wait_for()
    p.evaluate("location.hash='search/100%'")
    p.get_by_text("Results for", exact=False).first.wait_for()
    p.evaluate(
        "localStorage.setItem('queue:guest','{');localStorage.setItem('sound-v1','{')"
    )
    p.reload()
    p.get_by_text("Results for", exact=False).first.wait_for()
    assert not errors, errors
    player = p.locator("audio").element_handle()
    p.evaluate("location.hash='album/bad'")
    p.get_by_role("button", name="Go home").click()
    p.locator(".hero").wait_for()
    assert player.evaluate("a=>a===document.querySelector('audio')")
    browser.close()
    print("Navigation and invalid saved state passed")
