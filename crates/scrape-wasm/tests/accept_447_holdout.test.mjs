/** Holdout acceptance tests for the WASM part of the #447 batch. */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import { initSync, Soup, StreamingSoup } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

describe("batch holdout", () => {
	it("fails the stream on a UTF-16 label", () => {
		const soup = new StreamingSoup({ encoding: "utf-16le" });
		assert.throws(() => soup.write(new TextEncoder().encode("<p>")));
		assert.throws(() => soup.write(new Uint8Array([120])), {
			message: /the stream failed on an earlier call/,
		});
	});

	it("ignores attribute name case on HTML", () => {
		const tag = new Soup('<div ID="x"></div>').find("[ID]");
		assert.strictEqual(tag.get("ID"), "x");
		assert.strictEqual(tag.hasAttr("Id"), true);
	});
});
