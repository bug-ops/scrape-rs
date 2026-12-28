/**
 * Acceptance tests for #372 in WASM: StreamingSoup.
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
const decode = (data) => new TextDecoder().decode(data);

function rewrite(soup, chunks) {
	const out = chunks.map((chunk) => soup.write(bytes(chunk)));
	out.push(soup.end());
	return out.map(decode).join("");
}

describe("StreamingSoup", () => {
	it("shows elements and text split across chunks to the handlers", () => {
		const hrefs = [];
		let text = "";
		const soup = new StreamingSoup();
		soup.onElement("a[href]", (el) => hrefs.push(el.getAttribute("href")));
		soup.onText("p", (piece) => {
			text += piece;
		});

		const out = rewrite(soup, [
			"<a hr",
			"ef='/?a=1&amp;b=2'>l</a><p>a &amp",
			"; b</p>",
		]);

		assert.deepStrictEqual(hrefs, ["/?a=1&b=2"]);
		assert.strictEqual(text, "a &amp; b");
		assert.strictEqual(out, "<a href='/?a=1&amp;b=2'>l</a><p>a &amp; b</p>");
	});

	it("applies element edits to the output", () => {
		const soup = new StreamingSoup();
		soup.onElement("a", (el) => {
			assert.strictEqual(el.tagName(), "a");
			el.setAttribute("rel", "x");
			assert.ok(el.hasAttribute("rel"));
			el.removeAttribute("id");
			el.before("<b>");
			el.after("<i></i>", { html: true });
			el.setInnerContent("<n>");
		});

		const out = rewrite(soup, ["<a id=k>old</a>"]);

		assert.strictEqual(out, '&lt;b&gt;<a rel="x">&lt;n&gt;</a><i></i>');
	});

	it("rethrows the handler's own exception and ends the stream", () => {
		const boom = new TypeError("boom");
		const soup = new StreamingSoup();
		soup.onElement("a", () => {
			throw boom;
		});

		assert.throws(
			() => soup.write(bytes("<a></a>")),
			(error) => error === boom,
		);
		assert.throws(() => soup.write(bytes("<p></p>")));
	});

	it("takes a memory limit", () => {
		const soup = new StreamingSoup({ maxMemory: 64 * 1024 });
		soup.onElement("a", () => {});

		assert.throws(() => {
			soup.write(bytes('<a title="'));
			for (let i = 0; i < 64; i++) {
				soup.write(bytes("x".repeat(4096)));
			}
		}, /memory/i);
	});
});
