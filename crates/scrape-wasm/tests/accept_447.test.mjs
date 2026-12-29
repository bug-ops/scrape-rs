/**
 * Acceptance tests for the WASM part of the #447 batch.
 *
 * Needs the built package: `mise run wasm:build`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import {
	initSync,
	parseBatchBytes,
	Soup,
	StreamingSoup,
} from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

const bytes = (text) => new TextEncoder().encode(text);
const decode = (data) => new TextDecoder().decode(data);
const CYRILLIC = new Uint8Array([
	...bytes('<p title="'),
	0xcf,
	0xf0,
	...bytes('">'),
	0xcf,
	...bytes("</p>"),
]);

function rewrite(soup, chunks) {
	const out = chunks.map((chunk) =>
		soup.write(typeof chunk === "string" ? bytes(chunk) : chunk),
	);
	out.push(soup.end());
	return out.map(decode).join("");
}

const value = (object, name) =>
	typeof object[name] === "function" ? object[name]() : object[name];

describe("StreamingSoup", () => {
	it("reports the shared refusal messages", () => {
		const started = new StreamingSoup();
		started.write(bytes("<p>"));
		assert.throws(() => started.onElement("a", () => {}), {
			message: /handlers must be registered before the first write/,
		});

		const busy = new StreamingSoup();
		let message = "";
		busy.onElement("a", () => {
			try {
				busy.write(bytes("x"));
			} catch (error) {
				message = error.message;
			}
		});
		busy.write(bytes("<a>"));
		assert.match(
			message,
			/the stream cannot be used while it processes a chunk/,
		);
		busy.end();
		assert.throws(() => busy.write(bytes("x")), {
			message: /the stream has ended/,
		});

		const failed = new StreamingSoup();
		failed.onElement("a", () => {
			throw new Error("boom");
		});
		assert.throws(() => failed.write(bytes("<a>")), /boom/);
		assert.throws(() => failed.write(bytes("x")), {
			message: /the stream failed on an earlier call/,
		});
	});

	it("rejects tree-dependent selectors and compares decoded values", () => {
		const soup = new StreamingSoup();
		const rejected = { message: /depends on other elements/ };
		assert.throws(() => soup.onElement("div p", () => {}), rejected);
		assert.throws(() => soup.onText("li:first-child", () => {}), rejected);

		const seen = [];
		soup.onElement('a[title="A & B"]', (el) => seen.push(el.tagName()));
		rewrite(soup, ['<a title="A &amp; B">']);
		assert.deepStrictEqual(seen, ["a"]);
	});

	it("applies the encoding label", () => {
		const titles = [];
		const soup = new StreamingSoup({ encoding: "windows-1251" });
		soup.onElement("p", (el) => titles.push(el.getAttribute("title")));
		rewrite(soup, [CYRILLIC]);
		assert.deepStrictEqual(titles, ["\u041f\u0440"]);
	});

	it("passes the input through at the memory limit", () => {
		const html = `<a title="${"x".repeat(4000)}">t</a>`;
		const soup = new StreamingSoup({
			maxMemory: 1024,
			passThroughOnMemoryLimit: true,
		});
		soup.onElement("a", () => {});
		assert.strictEqual(rewrite(soup, html.match(/.{1,100}/g)), html);
		assert.strictEqual(soup.passedThrough, true);
	});

	it("runs doctype, comment and document end handlers", () => {
		const seen = [];
		const soup = new StreamingSoup();
		soup.onDoctype((doctype) => seen.push(value(doctype, "name")));
		soup.onComment((comment) => {
			seen.push(value(comment, "text"));
			comment.remove();
		});
		soup.onDocumentEnd((end) => end.append("<hr>", { html: true }));
		const out = rewrite(soup, ["<!DOCTYPE html><!--c--><p></p>"]);
		assert.deepStrictEqual(seen, ["html", "c"]);
		assert.strictEqual(out, "<!DOCTYPE html><p></p><hr>");
	});
});

describe("Soup", () => {
	it("parses fragment bytes, batch bytes and XML", () => {
		const options = { encoding: "windows-1251" };
		assert.strictEqual(
			Soup.parseFragmentBytes(CYRILLIC, options).find("p").text,
			"\u041f",
		);
		assert.deepStrictEqual(
			parseBatchBytes([CYRILLIC, bytes("<p>b</p>")], options).map(
				(s) => s.find("p").text,
			),
			["\u041f", "b"],
		);
		const xml = Soup.parseXml(
			'<Feed><media:Title lastMod="1">t</media:Title></Feed>',
		);
		assert.strictEqual(xml.find("media\\:title").name, "media:Title");
	});

	it("lists an attribute named __proto__ as an own key", () => {
		const { attrs } = new Soup('<a __proto__="1" b="2">k</a>').find("a");
		assert.strictEqual(
			Object.getOwnPropertyDescriptor(attrs, "__proto__")?.value,
			"1",
		);
		assert.strictEqual(Object.getPrototypeOf(attrs), Object.prototype);
	});
});
