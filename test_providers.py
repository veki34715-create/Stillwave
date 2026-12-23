import unittest
from providers import matches, yrc


class Sources(unittest.TestCase):
    def test_artist_and_duration(self):
        self.assertTrue(matches("Two!", ["One"], 60100, "Two", "one", 60))
        self.assertFalse(matches("Two", ["Other"], 60100, "Two", "one", 60))
        self.assertFalse(matches("Two", ["One"], 65000, "Two", "one", 60))

    def test_timing_in_milliseconds(self):
        rows = yrc("[800,820](800,200,0)Hi (1020,600,0)there")
        self.assertEqual(
            [(w["at"], w["end"]) for w in rows[0]["words"]], [(0.8, 1), (1.02, 1.62)]
        )
