import unittest
from unittest.mock import patch
from imports import Track, rank, parse, spotify
from playback import media
from fastapi import HTTPException


class ImportChecks(unittest.TestCase):
    def test_only_public_playlist_hosts(self):
        for url in [
            "https://localhost/playlist/x",
            "http://music.apple.com/us/playlist/foo/pl.12",
            "https://open.spotify.com.evil.example/playlist/abc",
            "https://soundcloud.com/artist/track",
        ]:
            with self.assertRaises(ValueError):
                parse(url)

    def test_public_spotify(self):
        html = '<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Set","trackList":[{"title":"Test","subtitle":"A","duration":130000}]}}}}}}</script>'
        with patch("imports.page", return_value=html):
            name, tracks = parse(
                "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=123"
            )
            self.assertEqual((name, tracks[0]["seconds"]), ("Set", 130))

    def test_selection_is_conservative(self):
        t = Track(title="Original", artist="Band", seconds=200)
        exact = dict(name="Original", artists=[dict(name="Band")], duration="3:20")
        alt = dict(exact, name="Original (Live)")
        for candidate in [
            alt,
            dict(exact, duration="4:30"),
            dict(exact, artists=[dict(name="Different")]),
        ]:
            result = rank(t, [candidate])
            self.assertFalse(result["exact"])
            self.assertEqual(result["options"], [candidate])
        self.assertEqual(
            rank(t, [alt, exact, exact]), dict(exact=True, options=[exact, alt])
        )

    def test_audio_identifier(self):
        with self.assertRaises(HTTPException):
            media("../example")


if __name__ == "__main__":
    unittest.main()
