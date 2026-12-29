/**
 * Acceptance tests for #456, #458 and #459 in WASM.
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
const oversized = `<a title='${"y".repeat(8192)}'>x</a>`;
// Cut at 3/4: a tag split across writes is held whole, and only held bytes count.
const cut = (oversized.length * 3) / 4;
const halves = [oversized.slice(0, cut), oversized.slice(cut)];

function rewrite(soup, chunks) {
	const out = chunks.map((chunk) => soup.write(bytes(chunk)));
	out.push(soup.end());
	return out.map(decode).join("");
}

const value = (object, name) =>
	typeof object[name] === "function" ? object[name]() : object[name];

describe("StreamingSoup end tags and pass-through", () => {
	it("inserts around the end tag", () => {
		const soup = new StreamingSoup();
		const names = [];
		soup.onEndTag("div", (end) => {
			names.push(value(end, "tagName"));
			end.before("<i>", { html: true });
			end.before("<t>");
			end.after("<b>", { html: true });
		});

		assert.strictEqual(
			rewrite(soup, ["<DIV>x</DIV>y"]),
			"<DIV>x<i>&lt;t&gt;</DIV><b>y",
		);
		assert.deepStrictEqual(names, ["div"]);
	});

	it("refuses an end tag used after its handler", () => {
		const soup = new StreamingSoup();
		let lent;
		soup.onEndTag("p", (end) => {
			lent = end;
		});
		rewrite(soup, ["<p>x</p>"]);

		assert.throws(() => lent.before("x"), {
			message: /the end tag can only be used inside its handler/,
		});
	});

	it("appends before the unchanged bytes at the switch", () => {
		const soup = new StreamingSoup({
			maxMemory: 4096,
			passThroughOnMemoryLimit: true,
		});
		soup.onElement("a", (el) => el.setAttribute("rel", "n"));
		soup.onPassThrough((pass) => pass.append("<m>", { html: true }));

		assert.strictEqual(
			rewrite(soup, ["<a>1</a>", ...halves, "<a>2</a>"]),
			`<a rel="n">1</a><m>${oversized}<a>2</a>`,
		);
	});

	it("matches a raw NUL byte in a value", () => {
		const soup = new StreamingSoup();
		let calls = 0;
		soup.onElement('p[title="x\\FFFD y"]', () => {
			calls += 1;
		});
		rewrite(soup, ['<p title="x\0y">t</p>']);

		assert.strictEqual(calls, 1);
	});

	it("refuses a handler that returns a promise", () => {
		const soup = new StreamingSoup();
		soup.onEndTag("p", async () => {});

		assert.throws(() => soup.write(bytes("<p></p>")), {
			message: /synchronous/,
		});
	});
});
