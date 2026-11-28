import assert from "node:assert/strict";
import { createRequire } from "node:module";
import test from "node:test";

const require = createRequire(import.meta.url);
const surfaces = require("../extension/lib/surfaces.js");

test("only enabled surfaces with a matching URL are selected", () => {
  assert.equal(
    surfaces.matchSurface("https://www.youtube.com/shorts/abc123", ["shorts"]),
    "shorts",
  );
  assert.equal(
    surfaces.matchSurface("https://www.youtube.com/watch?v=abc", ["shorts"]),
    null,
  );
  assert.equal(
    surfaces.matchSurface("https://youtube.com/shorts/abc", []),
    null,
    "an empty toggle set changes nothing",
  );
  assert.equal(
    surfaces.matchSurface("https://instagram.com/reels/ABC/", ["reels"]),
    "reels",
  );
  assert.equal(
    surfaces.matchSurface("https://www.facebook.com/reel/123", ["reels"]),
    "reels",
  );
  assert.equal(
    surfaces.matchSurface("https://instagram.com/stories/user/1/", ["stories"]),
    "stories",
  );
  assert.equal(
    surfaces.matchSurface("https://snapchat.com/spotlight/x", ["spotlight"]),
    "spotlight",
  );
  assert.equal(
    surfaces.matchSurface("https://www.tiktok.com/foryou", ["foryou"]),
    "foryou",
  );
});

test("a malformed URL or host suffix cannot select a surface", () => {
  assert.equal(surfaces.matchSurface("not a url", ["shorts"]), null);
  assert.equal(
    surfaces.matchSurface("https://youtube.com.evil.test/shorts/x", ["shorts"]),
    null,
  );
  assert.equal(
    surfaces.matchSurface("https://notyoutube.com/shorts/x", ["shorts"]),
    null,
  );
});

test("the selector pack is versioned and degrades instead of allowing silently", () => {
  assert.equal(surfaces.VERSION, 1);
  assert.deepEqual(surfaces.selectorsFor("shorts").length > 0, true);
  assert.deepEqual(surfaces.selectorsFor("unknown"), []);
  assert.deepEqual(surfaces.degradationFor("shorts", true), null);
  assert.deepEqual(surfaces.degradationFor("shorts", false), {
    kind: "shorts",
    version: 1,
    status: "Degraded",
  });
});

test("enabled surfaces come from the daemon policy, not local guesses", () => {
  const policy = {
    surfaces: [
      { kind: "shorts", enabled: true },
      { kind: "reels", enabled: false },
      { kind: "foryou", enabled: true },
      { kind: "made-up", enabled: true },
    ],
  };
  assert.deepEqual(surfaces.enabledFromPolicy(policy), ["shorts", "foryou"]);
  assert.deepEqual(surfaces.enabledFromPolicy({}), []);
  assert.deepEqual(surfaces.enabledFromPolicy(null), []);
});
