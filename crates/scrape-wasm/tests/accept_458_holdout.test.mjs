/**
 * Holdout acceptance tests for #458 and #459 in WASM.
 *
 * Needs the built package: `mise run wasm:build`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import { initSync, StreamingSoup } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

const bytes = (text) => new TextEncoder().encode(text);
// Cut at 3/4: a tag split across writes is held whole, and only held bytes count.
const tag = `<a title='${"y".repeat(8192)}'>x</a>`;
const halves = [
	tag.slice(0, (tag.length * 3) / 4),
	tag.slice((tag.length * 3) / 4),
].map((half) => bytes(half));
const passing = () =>
	new StreamingSoup({ maxMemory: 4096, passThroughOnMemoryLimit: true });

describe("StreamingSoup new handlers", () => {
	it("refuses a pass-through used after its handler", () => {
		const soup = passing();
		soup.onElement("a", () => {});
		let lent;
		soup.onPassThrough((pass) => {
			lent = pass;
		});
		for (const half of halves) soup.write(half);

		assert.throws(() => lent.append("x"), {
			message: /the pass-through can only be used inside its handler/,
		});
	});

	it("throws what an end tag or pass-through handler threw", () => {
		const boom = new Error("boom");
		const fail = () => {
			throw boom;
		};
		const ends = new StreamingSoup();
		ends.onEndTag("p", fail);
		assert.throws(() => ends.write(bytes("<p></p>")), boom);

		const switches = passing();
		switches.onElement("a", () => {});
		switches.onPassThrough(fail);
		assert.throws(() => {
			for (const half of halves) switches.write(half);
		}, boom);
	});
});
