import assert from "node:assert/strict";

import { splitPosition } from "../src/lib/shell/split-layout.ts";
import { tabDropIndex, tabDropTarget } from "../src/lib/shell/tab-drag.ts";

// Centres sit at 50, 150, 250, and 350.
const rects = [
  { left: 0, width: 100 },
  { left: 100, width: 100 },
  { left: 200, width: 100 },
  { left: 300, width: 100 },
];

assert.equal(tabDropIndex(rects, 40, 3), 0, "moving left, past the first centre, lands at the start");
assert.equal(tabDropIndex(rects, 100, 2), 1, "moving left lands before the first centre to the right of the pointer");
assert.equal(tabDropIndex(rects, 250, 0), 2, "moving right lands before the first centre to the right of the pointer");
assert.equal(tabDropIndex(rects, 150, 1), 1, "a pointer on the dragged tab's centre keeps its index");
assert.equal(tabDropIndex(rects, -20, 2), 0, "a pointer past the left end clamps to the start");
assert.equal(tabDropIndex(rects, 10_000, 0), 3, "a pointer past the right end clamps to the last index");
assert.equal(tabDropIndex(rects, 10_000, 3), 3, "dragging the last tab past the end stays on itself");
assert.equal(tabDropIndex([{ left: 0, width: 80 }], 10, 0), 0, "a single tab stays at 0");
assert.equal(tabDropIndex([{ left: 0, width: 80 }], 10_000, 0), 0, "a single tab stays at 0 past its end");
assert.equal(tabDropIndex([], 0, 0), 0, "no tabs yields 0");

const strip = { left: 200, top: 5, right: 800, bottom: 40 };
const peer = { ...strip, left: 800, right: 1200 };
const content = { left: 200, right: 1400, top: 44, bottom: 900 };
assert.equal(tabDropTarget(850, 20, strip, peer, null), "other");
assert.equal(tabDropTarget(560, 20, strip, peer, null), "strip");
assert.equal(tabDropTarget(799, 100, strip, null, content), null);
assert.equal(tabDropTarget(800, 100, strip, null, content), "new-right");
assert.equal(tabDropTarget(800, 900, strip, null, content), null);
assert.equal(tabDropTarget(900, 100, strip, peer, null), null);
assert.equal(splitPosition(959.9, 0.5), null);
assert.equal(splitPosition(960, 0.7), 480);
assert.equal(splitPosition(1100, 0.8), 620);
assert.equal(splitPosition(1100, 0.1), 480);
assert.equal(splitPosition(1400, 0.6), 840);
console.log("tab drag checks passed");
