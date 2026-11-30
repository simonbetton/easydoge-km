import assert from "node:assert/strict";
import { copyFile, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { after, test } from "node:test";

// Load the shipped JS entry point with a minimal stand-in for the Expo host.
const fixture = await mkdtemp(join(tmpdir(), "easydoge-km-expo-test-"));
after(() => rm(fixture, { recursive: true, force: true }));
const expo = join(fixture, "node_modules", "expo");
await mkdir(expo, { recursive: true });
await writeFile(join(expo, "package.json"), '{"type":"module","exports":"./index.js"}');
await writeFile(join(expo, "index.js"), "export function requireNativeModule() { return {}; }");
const entry = join(fixture, "index.mjs");
await copyFile(new URL("../build/index.js", import.meta.url), entry);
const { MAX_KOINU, koinuFromBigInt } = await import(pathToFileURL(entry));

test("koinuFromBigInt preserves the amount across the uint64 range", () => {
  assert.equal(koinuFromBigInt(0n), "0");
  assert.equal(koinuFromBigInt(9007199254740993n), "9007199254740993");
  assert.equal(koinuFromBigInt(MAX_KOINU), "18446744073709551615");
});

test("koinuFromBigInt rejects numbers and other runtime input types", () => {
  const roundedNumber = JSON.parse("9007199254740993");
  for (const value of [roundedNumber, 1, "1", true, null, undefined, {}]) {
    assert.throws(() => koinuFromBigInt(value), {
      name: "TypeError",
      message: "koinu amount must be a bigint",
    });
  }
});

test("koinuFromBigInt rejects bigint values outside the uint64 range", () => {
  assert.throws(() => koinuFromBigInt(-1n), RangeError);
  assert.throws(() => koinuFromBigInt(MAX_KOINU + 1n), RangeError);
});
