/** Holdout acceptance tests (WASM). */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { it } from "node:test";

import { initSync, parseBatch, Soup, SoupConfig } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

it("accepts a boxed or missing argument only where documented", () => {
	assert.throws(() => new Soup(new String("<p>")), { name: "TypeError" });
	assert.throws(() => Soup.parseFragment("<p>", "div", 1), {
		name: "TypeError",
	});
});

it("keeps a config usable after a failed parse", () => {
	const config = new SoupConfig();
	config.maxDepth = 1;
	assert.throws(() => new Soup("<div><div>", config), { name: "Error" });
	assert.throws(() => parseBatch(["<div><div>"], config), /document 0/);
	assert.strictEqual(config.maxDepth, 1);
});

it("accepts the upper end of maxDepth", () => {
	const config = new SoupConfig();
	config.maxDepth = 2 ** 32 - 1;
	assert.strictEqual(config.maxDepth, 2 ** 32 - 1);
});

it("rejects typed arrays where a string or a string array is expected", () => {
	const bytes = new Uint8Array([60, 112, 62]);
	assert.throws(() => new Soup(bytes), {
		name: "TypeError",
		message: /string expected/,
	});
	assert.throws(() => parseBatch(bytes));
	assert.throws(() => parseBatch(new Set(["<p>"])));
});
