/**
 * Shared text, byte and selector cases in WASM (#363, #364, #365, #370, #371).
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

const FILES = ["io_cases.json", "io_cases_holdout.json"].map((name) =>
	JSON.parse(
		readFileSync(
			new URL(`../../../tests/shared/${name}`, import.meta.url),
			"utf8",
		),
	),
);
const CASES = Object.fromEntries(
	["text", "bytes", "select"].map((section) => [
		section,
		FILES.flatMap((file) => file[section]),
	]),
);

for (const c of CASES.text) {
	it(`text case ${c.id}`, () => {
		const soup = new Soup(c.html, { includeComments: c.include_comments });
		const target = c.selector === null ? soup : soup.find(c.selector);

		assert.strictEqual(
			target.getText({ separator: c.separator, strip: c.strip }),
			c.expected,
		);
	});
}

for (const c of CASES.bytes) {
	it(`byte case ${c.id}`, () => {
		const options = {};
		if (c.label !== null) options.encoding = c.label;
		if (c.fallback !== null) options.fallback = c.fallback;
		const data = Uint8Array.from(c.hex.match(/../g), (pair) =>
			Number.parseInt(pair, 16),
		);

		const soup = Soup.fromBytes(data, options);
		const { name, source, hadReplacements } = soup.encoding;

		assert.deepStrictEqual(
			{
				text: soup.text,
				encoding: name,
				source,
				had_replacements: hadReplacements,
			},
			c.expected,
		);
	});
}

for (const c of CASES.select) {
	it(`select case ${c.id}`, () => {
		const soup = new Soup(c.html);

		if (c.expected === null) {
			assert.throws(() => soup.findAll(c.selector));
		} else {
			assert.deepStrictEqual(
				soup.findAll(c.selector).map((tag) => tag.get("id")),
				c.expected,
			);
		}
	});
}
