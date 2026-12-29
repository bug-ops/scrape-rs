/**
 * Limits on attributes per tag and on nodes the parser creates on its own.
 *
 * Runs the built package: `mise run wasm:build`, then `mise run wasm:test-args`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import { initSync, Soup, SoupConfig } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

// Needs far more elements than it has tags.
const recreating = Array.from(
	{ length: 64 },
	(_, i) => `<p><b id=${i}></p>`,
).join("");

describe("parse limits", () => {
	it("has defaults and checked setters", () => {
		const config = new SoupConfig();
		assert.strictEqual(config.maxAttributes, 1024);
		assert.strictEqual(config.maxExtraNodes, 100000);

		for (const name of ["maxAttributes", "maxExtraNodes"]) {
			assert.throws(() => (config[name] = -1), { name: "RangeError" });
			assert.throws(() => (config[name] = "1"), { name: "TypeError" });
		}
	});

	it("rejects a tag with too many attributes", () => {
		assert.throws(
			() => new Soup("<p>\n<a x y z>", { maxAttributes: 2 }),
			/attributes on a tag at line 2/,
		);
	});

	it("rejects a document that needs too many extra nodes", () => {
		assert.throws(
			() => new Soup(recreating, { maxExtraNodes: 100 }),
			/more than 100 extra nodes/,
		);
	});
});
