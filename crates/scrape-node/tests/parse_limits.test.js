/** Limits on attributes per tag and on nodes the parser creates on its own. */

const assert = require("node:assert");
const { describe, it } = require("node:test");

const { Soup, parseBatch } = require("..");

// Needs far more elements than it has tags.
const recreating = Array.from({ length: 64 }, (_, i) => `<p><b id=${i}></p>`).join("");

describe("parse limits", () => {
	it("rejects a tag with too many attributes", () => {
		const config = { maxAttributes: 2 };

		assert.throws(() => new Soup("<p>\n<a x y z>", config), /attributes on a tag at line 2/);
		assert.throws(() => Soup.parseFragment("<a x y z>", undefined, config), /attributes/);
		assert.strictEqual(new Soup("<a x y z>").find("a").hasAttr("z"), true);
	});

	it("rejects a document that needs too many extra nodes", () => {
		assert.throws(() => new Soup(recreating, { maxExtraNodes: 100 }), /more than 100 extra nodes/);
		assert.ok(new Soup(recreating).find("b"));
	});

	it("applies the limits to a batch", () => {
		assert.throws(() => parseBatch(["<a x y z>"], { maxAttributes: 2 }), /attributes on a tag/);
	});

	it("checks the values", () => {
		for (const name of ["maxAttributes", "maxExtraNodes"]) {
			assert.throws(() => new Soup("<p>", { [name]: -1 }), new RegExp(name));
		}
	});
});
