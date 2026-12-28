/**
 * Acceptance tests for #365 in WASM: separator and strip options.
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

it("getText joins and strips pieces on Soup and Tag", () => {
	const soup = new Soup("<ul>\n <li> one <b>x</b></li>\n <li></li>\n</ul>");
	const ul = soup.find("ul");

	for (const target of [soup, ul]) {
		assert.strictEqual(
			target.getText({ separator: "|", strip: true }),
			"one|x",
		);
	}
	assert.strictEqual(ul.getText({ separator: "|" }), " one |x");
	assert.strictEqual(ul.getText({ strip: true }), "onex");
	assert.strictEqual(ul.getText(), ul.text);
	assert.strictEqual(ul.getText({}), ul.text);
});
