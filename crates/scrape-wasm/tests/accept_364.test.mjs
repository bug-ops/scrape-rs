/**
 * Acceptance tests for #364 in WASM: byte input.
 *
 * Needs the built package: `mise run wasm:build`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { it } from "node:test";

import { initSync, Soup } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

// windows-1251 bytes of "<h1>Привет</h1>"
const BODY = [
	0x3c, 0x68, 0x31, 0x3e, 0xcf, 0xf0, 0xe8, 0xe2, 0xe5, 0xf2, 0x3c, 0x2f, 0x68,
	0x31, 0x3e,
];

it("fromBytes decodes by meta, label and fallback and reports which", () => {
	const meta = [
		...new TextEncoder().encode('<meta charset="windows-1251">'),
		...BODY,
	];
	for (const [data, options, source] of [
		[meta, undefined, "meta"],
		[BODY, { encoding: "windows-1251" }, "caller"],
		[BODY, { fallback: "windows-1251" }, "fallback"],
	]) {
		const soup = Soup.fromBytes(new Uint8Array(data), options);
		assert.strictEqual(soup.find("h1").text, "Привет");
		const { name, source: actual, hadReplacements } = soup.encoding;
		assert.deepStrictEqual(
			[name, actual, hadReplacements],
			["windows-1251", source, false],
		);
	}
});

it("string input has no encoding and fromBytes rejects non-bytes", () => {
	assert.strictEqual(new Soup("<p>x</p>").encoding, null);
	for (const data of [undefined, null, "<p>", 5, {}]) {
		assert.throws(() => Soup.fromBytes(data), `${data}`);
	}
	assert.strictEqual(new Soup("<p>ok</p>").find("p").text, "ok");
});
