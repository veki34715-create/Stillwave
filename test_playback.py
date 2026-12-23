import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from playback import Transfer


class ProgressiveRead(unittest.TestCase):
    def test_rename_between_path_check_and_open(self):
        for error in (PermissionError, FileNotFoundError):
            with self.subTest(error=error):
                self.check_rename(error)

    def check_rename(self, error):
        with tempfile.TemporaryDirectory() as folder:
            task = Transfer("abcdefghijk")
            task.path = Path(folder) / "audio.webm"
            task.part = Path(folder) / "audio.webm.part"
            task.part.write_bytes(b"0123456789")
            task.received = task.total = 10
            original = Path.open

            def finish_then_open(path, *args, **kwargs):
                if path == task.part:
                    task.part.rename(task.path)
                    task.done = True
                    raise error(path)
                return original(path, *args, **kwargs)

            with patch.object(Path, "open", finish_then_open):
                self.assertEqual(b"".join(task.read(2, 8)), b"2345678")

    def test_memory_prefix_before_disk_write(self):
        with tempfile.TemporaryDirectory() as folder:
            task = Transfer("abcdefghijk")
            task.path = Path(folder) / "audio"
            task.part = Path(folder) / "partial"
            task.seed = b"012345"
            task.received = len(task.seed)
            task.total = 10
            body = task.read(2, 8)
            self.assertEqual(next(body), b"2345")
            task.path.write_bytes(b"0123456789")
            task.done = True
            self.assertEqual(b"".join(body), b"678")

    def test_urgent_hint_survives_busy_background_pool(self):
        from concurrent.futures import Future
        from playback import warm

        pending = {str(i): (float("inf"), Future()) for i in range(3)}
        with (
            patch("playback.pending", pending),
            patch("playback.intent_worker") as worker,
        ):
            self.assertFalse(warm("abcdefghijk")["accepted"])
            self.assertTrue(warm("abcdefghijk", urgent=True)["accepted"])
            worker.submit.assert_called_once()
