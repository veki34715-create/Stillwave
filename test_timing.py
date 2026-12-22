import unittest
import numpy as np
from timing import match, vocab


class Alignment(unittest.TestCase):
    def test_onsets(self):
        frames = "_H_I__|___A_L_L_"
        scores = np.full((len(frames), 32), -100.0)
        for i, c in enumerate(frames):
            scores[i, 0 if c == "_" else vocab[c]] = 0
        self.assertEqual(match(scores, ["HI", "ALL"]), [1, 10])

        self.assertEqual(match(scores, ["HI", "ALL"], spans=True), [(1, 4), (10, 15)])

    def test_too_short(self):
        self.assertEqual(match(np.zeros((2, 32)), ["HELLO"]), [])

    def test_model_indices(self):
        self.assertEqual([vocab[c] for c in "ENI|Z"], [5, 9, 10, 4, 31])
