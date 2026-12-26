import test from "node:test";
import assert from "node:assert/strict";
import { parseScore, progress } from "./score.js";
test("enhanced LRC preserves exact boundaries", () => {
  const data = parseScore(
    "[00:02.00]<00:02.00>Hello <00:02.51>world<00:03.40>",
    10,
  );
  assert.deepEqual(
    data.lines[0].words.map((w) => [w.at, w.end]),
    [
      [2, 2.51],
      [2.51, 3.4],
    ],
  );
});
test("syllable gaps hold the highlight", () => {
  const word = {
    text: "tune",
    segments: [
      { text: "tu", at: 1, end: 1.5 },
      { text: "ne", at: 2, end: 3 },
    ],
  };
  assert.equal(progress(word, 1.75), 0.5);
  assert.equal(progress(word, 2.5), 0.75);
});
test("plain lyrics stay untimed and unsafe XML is rejected", () => {
  assert.ok(parseScore("An untimed line", 120).plain);
  assert.throws(() => parseScore("<!DOCTYPE foo>", 120));
});
