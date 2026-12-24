"""Isolated UI checks. Stub every network request, including account and social data."""

from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

dist = Path(__file__).parent.resolve() / "dist"
origin = "http://127.0.0.1:8787"
artist = {"name": "Test Artist", "id": "abc", "img": "/cover.svg"}
songs = [
    {"name": "Track " + str(i), "id": "abc" + str(i), "artists": [artist]}
    for i in range(5)
]
catalog = {"songs": songs, "artists": [artist], "albums": []}
profiles = []


def serve(route):
    req = route.request
    url = urlparse(req.url)
    if url.hostname and url.hostname.endswith(".supabase.co"):
        table = url.path.split("/")[-1]
        if table == "sw_profiles" and req.method == "POST":
            profiles[:] = [
                req.post_data_json,
                {"id": "other", "handle": "listener", "bio": "Hello"},
            ]
        return route.fulfill(
            json={
                "sw_profiles": profiles,
                "sw_links": [{"sender": "other", "recipient": "demo"}],
            }.get(table, [])
        )
    if url.hostname != "127.0.0.1":
        return route.abort()
    if url.path.startswith("/api/"):
        return route.fulfill(json=catalog if url.path == "/api/home" else {})
    asset = (dist / (url.path.lstrip("/") or "index.html")).resolve()
    if not asset.is_relative_to(dist) or not asset.is_file():
        return route.abort()
    return route.fulfill(path=asset)


with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="msedge", headless=True)
    p = browser.new_page(viewport={"width": 1334, "height": 849})
    p.set_default_timeout(5000)
    p.route("**/*", serve)
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.add_init_script(
        """localStorage.setItem("sb-zsflblkuqbcwhglrdnlu-auth-token",JSON.stringify({access_token:"test",refresh_token:"test",expires_at:Math.floor(Date.now()/1000)+3600,user:{id:"demo",email:"demo@example.invalid"}}));localStorage.setItem("dark","true");localStorage.setItem("sound-v1",JSON.stringify({color:"#9255df"}));"""
    )
    p.goto(origin)

    def click(text):
        p.get_by_role("button", name=text, exact=True).first.click()

    p.locator(".hero").wait_for()
    click("Friends")
    p.get_by_label("Public handle").fill("night_shift")
    p.get_by_label("Bio").fill("Dream pop, shoegaze and late-night playlists.")
    for width in [1334, 780, 900, 960, 820]:
        p.set_viewport_size({"width": width, "height": 849})
        p.wait_for_timeout(200)
        card = p.locator(".friendEditor")
        assert card.evaluate(
            """f=>{const box=f.getBoundingClientRect();return [...f.querySelectorAll("button,input,textarea")].every(e=>{const r=e.getBoundingClientRect();return r.bottom<box.bottom&&r.right<box.right&&r.left>box.left})}"""
        )
        card.screenshot(path=f"release/friends-{width}.png")
    p.get_by_label("Bio").fill("x" * 160)
    assert p.locator(".panel").evaluate("n=>n.scrollWidth===n.clientWidth")
    click("Publish profile")
    click("Requests")
    expect(p.get_by_text("@listener", exact=True)).to_be_visible()
    click("Close")
    click("Queue")
    click("Clear other tracks")
    expect(p.locator(".panel .row")).to_have_count(1)
    click("Undo")
    expect(p.locator(".panel .row")).to_have_count(5)
    click("Shuffle upcoming")
    expect(p.locator(".panel .row .title").first).to_have_text("Track 0")
    click("Stop after song")
    click("Save as playlist")
    p.get_by_placeholder("Playlist name").fill("My picks")
    click("Create")
    click("Duplicate")
    p.get_by_placeholder("Playlist name").fill("Play it again")
    click("Create")
    expect(p.locator("main h1")).to_have_text("Play it again")
    click("Queue all")
    click("Queue")
    click("Remove duplicates")
    expect(p.locator(".panel .row")).to_have_count(5)
    click("Undo")
    expect(p.locator(".panel .row")).to_have_count(10)
    assert not errors, errors
    print("Friends profile, requests, queue, playlist and undo passed")
    browser.close()
