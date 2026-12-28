/**
 * Holdout acceptance tests for #372 in WASM.
 *
 * Needs the built package: `mise run wasm:build`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { it } from "node:test";

import { initSync, StreamingSoup } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

const bytes = (text) => new TextEncoder().encode(text);
const decode = (data) => new TextDecoder().decode(data);

it("rejects a maxMemory outside u32 integers and an invalid selector", () => {
	assert.strictEqual(typeof StreamingSoup, "function");
	for (const maxMemory of [-1, 1.5, Number.NaN, 2 ** 32]) {
		assert.throws(() => new StreamingSoup({ maxMemory }), `${maxMemory}`);
	}
	assert.throws(() => new StreamingSoup().onElement("div[", () => {}));
});

it("offers the remaining content methods", () => {
	const soup = new StreamingSoup();
	soup.onElement("a", (el) => {
		el.prepend("p");
		el.append("q");
	});
	soup.onElement("b", (el) => el.replace("<r>", { html: true }));
	soup.onElement("i", (el) => el.remove());
	soup.onElement("u", (el) => el.removeAndKeepContent());

	const out = [
		soup.write(bytes("<a>-</a><b>1</b><i>2</i><u>3</u>")),
		soup.end(),
	];

	assert.strictEqual(out.map(decode).join(""), "<a>p-q</a><r>3");
});
