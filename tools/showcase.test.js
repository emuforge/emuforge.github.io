const test = require("node:test");
const assert = require("node:assert/strict");
const { nextMode, shotImageForMode, stepIndex } = require("../assets/showcase.js");

test("nextMode toggles strictly between dark and light", () => {
  assert.equal(nextMode("dark"), "light");
  assert.equal(nextMode("light"), "dark");
  assert.equal(nextMode("anything"), "light");
});

test("shotImageForMode selects dark or light URL with safe fallback", () => {
  const shot = { dark: "/frontend/showcase/a-dark.webp", light: "/frontend/showcase/a-light.webp" };
  assert.equal(shotImageForMode(shot, "dark"), "/frontend/showcase/a-dark.webp");
  assert.equal(shotImageForMode(shot, "light"), "/frontend/showcase/a-light.webp");
  assert.equal(shotImageForMode({ dark: "/a.webp" }, "light"), "/a.webp");
  assert.equal(shotImageForMode(null, "dark"), "");
});

test("stepIndex wraps cleanly forward and backward", () => {
  assert.equal(stepIndex(0, -1, 5), 4);
  assert.equal(stepIndex(4, 1, 5), 0);
  assert.equal(stepIndex(2, 1, 5), 3);
  assert.equal(stepIndex(0, 1, 0), 0);
});
