/**
 * Argument checks of the WASM package (#430); the Node.js runner reads the same case list.
 * The cases after it cover what only this package does with JavaScript objects.
 *
 * Runs the built package through its JavaScript glue, which the Rust browser tests skip:
 * `mise run wasm:build`, then `mise run wasm:test-args`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import shared from "../../../tests/shared/js_arguments.cjs";
import {
	CompiledSelector,
	initSync,
	parseBatch,
	parseBatchBytes,
	Soup,
	SoupConfig,
} from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

shared.runArgumentCases({
	runtime: "wasm",
	Soup,
	SoupConfig,
	CompiledSelector,
	parseBatch,
	parseBatchBytes,
});

describe("JavaScript objects", () => {
	it("lists attrs in source order, after integer-like names", () => {
		const attrs = new Soup('<a z="1" 2="x" b="2" 1="y" z="3"></a>').find(
			"a",
		).attrs;

		assert.deepStrictEqual(Object.keys(attrs), ["1", "2", "z", "b"]);
	});

	it("propagates the error of a throwing config getter", () => {
		for (const option of [
			"maxDepth",
			"strictMode",
			"preserveWhitespace",
			"includeComments",
		]) {
			const thrown = new Error(option);
			const config = Object.defineProperty({}, option, {
				get() {
					throw thrown;
				},
			});

			for (const run of [
				() => new Soup("<p>", config),
				() => Soup.parseFragment("<p>", "div", config),
				() => parseBatch(["<p>"], config),
			]) {
				assert.throws(run, (error) => error === thrown, option);
			}
		}
		assert.strictEqual(new Soup("<p>ok</p>").find("p").text, "ok");
	});
});
