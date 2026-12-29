/** Acceptance tests for the Node.js part of the #447 batch. */

const { describe, it } = require("node:test");
const assert = require("node:assert");

const { Soup, StreamingSoup, parseBatchBytes } = require("..");

const bytes = (text) => Buffer.from(text, "latin1");
const CYRILLIC = Buffer.from([
	...bytes('<p title="'),
	0xcf,
	0xf0,
	...bytes('">'),
	0xcf,
	...bytes("</p>"),
]);

function rewrite(soup, chunks) {
	const out = chunks.map((chunk) => soup.write(Buffer.from(chunk)));
	out.push(soup.end());
	return Buffer.concat(out);
}

const value = (object, name) =>
	typeof object[name] === "function" ? object[name]() : object[name];

describe("StreamingSoup refusals", () => {
	it("refuses registration after the first write", () => {
		const soup = new StreamingSoup();
		soup.write(bytes("<p>"));
		assert.throws(() => soup.onElement("a", () => {}), {
			message: /handlers must be registered before the first write/,
		});
	});

	it("refuses a call from a handler as busy", () => {
		const soup = new StreamingSoup();
		let message = "";
		soup.onElement("a", () => {
			try {
				soup.write(bytes("x"));
			} catch (error) {
				message = error.message;
			}
		});
		soup.write(bytes("<a>"));
		assert.match(message, /the stream cannot be used while it processes a chunk/);
	});

	it("refuses a call after end", () => {
		const soup = new StreamingSoup();
		soup.end();
		assert.throws(() => soup.write(bytes("x")), { message: /the stream has ended/ });
	});

	it("refuses a call after a failure", () => {
		const soup = new StreamingSoup();
		soup.onElement("a", () => {
			throw new Error("boom");
		});
		assert.throws(() => soup.write(bytes("<a>")), /boom/);
		assert.throws(() => soup.write(bytes("x")), {
			message: /the stream failed on an earlier call/,
		});
	});
});

describe("StreamingSoup selectors and options", () => {
	it("rejects tree-dependent selectors", () => {
		for (const selector of ["div p", "a > b", "li:first-child", "a, div p"]) {
			const soup = new StreamingSoup();
			for (const method of ["onElement", "onText"]) {
				assert.throws(() => soup[method](selector, () => {}), `${method} ${selector}`);
			}
		}
	});

	it("compares decoded attribute values", () => {
		const seen = [];
		const soup = new StreamingSoup();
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
		const data = bytes(`<a title="${"x".repeat(4000)}">t</a>`);
		const soup = new StreamingSoup({ maxMemory: 1024, passThroughOnMemoryLimit: true });
		soup.onElement("a", () => {});
		const chunks = [];
		for (let i = 0; i < data.length; i += 100) {
			chunks.push(data.subarray(i, i + 100));
		}
		assert.deepStrictEqual(rewrite(soup, chunks), data);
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
		assert.strictEqual(out.toString(), "<!DOCTYPE html><p></p><hr>");
	});
});

describe("Soup", () => {
	it("parses fragment and batch bytes with a label", () => {
		const fragment = Soup.parseFragmentBytes(CYRILLIC, { encoding: "windows-1251" });
		assert.strictEqual(fragment.find("p").text, "\u041f");
		const batch = parseBatchBytes([CYRILLIC, bytes("<p>b</p>")], {
			encoding: "windows-1251",
		});
		assert.deepStrictEqual(
			batch.map((soup) => soup.find("p").text),
			["\u041f", "b"],
		);
	});

	it("parses XML keeping names and case", () => {
		const soup = Soup.parseXml('<Feed><media:Title lastMod="1">t</media:Title></Feed>');
		const title = soup.find("media\\:title");
		assert.strictEqual(title.name, "media:Title");
		assert.strictEqual(title.get("lastMod"), "1");
	});

	it("ignores attribute name case on HTML", () => {
		const tag = new Soup('<div ID="x"></div>').find("[ID]");
		assert.strictEqual(tag.get("ID"), "x");
		assert.strictEqual(tag.hasAttr("Id"), true);
	});

	it("lists an attribute named __proto__ as an own key", () => {
		const { attrs } = new Soup('<a __proto__="1" b="2">k</a>').find("a");
		assert.ok(Object.hasOwn(attrs, "__proto__"));
		assert.strictEqual(Object.getOwnPropertyDescriptor(attrs, "__proto__").value, "1");
		assert.strictEqual(Object.getPrototypeOf(attrs), Object.prototype);
		assert.strictEqual(attrs.b, "2");
	});

	it("cannot be called without new", () => {
		for (const [name, Class] of [
			["Soup", Soup],
			["StreamingSoup", StreamingSoup],
		]) {
			assert.throws(() => Class("<p>x</p>"), {
				name: "TypeError",
				message: `Class constructor ${name} cannot be invoked without 'new'`,
			});
		}
	});
});
