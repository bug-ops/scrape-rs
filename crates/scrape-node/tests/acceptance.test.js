/**
 * Acceptance tests for #271 (configured parse errors) and #275 (binding parity).
 */

const { describe, it } = require("node:test");
const assert = require("node:assert");

const { Soup, parseBatch } = require("..");

const STRAY_END_TAG = "<!DOCTYPE html><html><body></span></body></html>";

describe("acceptance: parse errors", () => {
	it("throws in strict mode on malformed input", () => {
		assert.throws(() => new Soup(STRAY_END_TAG, { strictMode: true }));
		assert.doesNotThrow(() => new Soup(STRAY_END_TAG));
	});

	it("throws when maxDepth is exceeded", () => {
		assert.throws(() => new Soup("<div><div><div>x</div></div></div>", { maxDepth: 2 }));
		assert.throws(() => Soup.parseFragment("<div>".repeat(10), "body", { maxDepth: 3 }));
	});

	it("accepts blank input", () => {
		assert.strictEqual(new Soup("", { strictMode: true }).find("p"), null);
	});

	it("parseBatch names the first failing index", () => {
		const deep = "<div>".repeat(600);
		const documents = [...Array(7).fill("<p>x</p>"), deep, deep];

		assert.throws(() => parseBatch(documents), /\b7\b/);
	});
});

describe("acceptance: tag parity", () => {
	it("childrenByName ignores ASCII case", () => {
		const tag = new Soup("<section><div>a</div><p>b</p></section>").find("section");

		assert.deepStrictEqual(
			tag.childrenByName("DIV").map((child) => child.text),
			["a"],
		);
	});

	it("textNodes returns descendants in document order", () => {
		const tag = new Soup("<div>a<b>b<i>c</i></b>d</div>").find("div");

		assert.deepStrictEqual(tag.textNodes, ["a", "b", "c", "d"]);
	});
});
