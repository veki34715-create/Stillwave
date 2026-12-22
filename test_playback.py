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
