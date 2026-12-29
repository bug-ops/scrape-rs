/** Holdout acceptance tests for the Node.js part of the #447 batch. */

const { describe, it } = require("node:test");
const assert = require("node:assert");

const { Soup, StreamingSoup } = require("..");

describe("batch holdout", () => {
	it("keeps compound selectors supported", () => {
		for (const selector of ["a.x[href]", ":not(.y)", "a, b"]) {
			new StreamingSoup().onElement(selector, () => {});
		}
	});

	it("reports passedThrough false by default", () => {
		const soup = new StreamingSoup();
		soup.write(Buffer.from("<p>"));
		assert.strictEqual(soup.passedThrough, false);
	});

	it("fails the stream on a UTF-16 byte order mark", () => {
		const soup = new StreamingSoup();
		assert.throws(() => soup.write(Buffer.from([0xff, 0xfe, 0x3c, 0x00])));
		assert.throws(() => soup.write(Buffer.from("x")), {
			message: /the stream failed on an earlier call/,
		});
	});

	it("does not pollute the prototype through attrs", () => {
		const { attrs } = new Soup('<a __proto__="x">k</a>').find("a");
		assert.deepStrictEqual(Object.keys(attrs), ["__proto__"]);
		assert.strictEqual({}.x, undefined);
	});

	it("still constructs with new and through a subclass", () => {
		class Mine extends Soup {}
		assert.strictEqual(new Soup("<p>a</p>").find("p").text, "a");
		assert.ok(new Mine("<p>a</p>") instanceof Soup);
	});
});
