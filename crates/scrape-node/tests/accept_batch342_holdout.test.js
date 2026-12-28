/** Holdout acceptance tests (Node.js). */

const { it } = require("node:test");
const assert = require("node:assert");

const { Soup } = require("..");

it("rejects a bad maxDepth in fromFile", () => {
	assert.throws(() => Soup.fromFile(__filename, { maxDepth: -5 }));
});

it("equals is false between a fragment and a document", () => {
	const a = new Soup("<p>x</p>").find("p");
	const b = Soup.parseFragment("<p>x</p>").find("p");
	assert.strictEqual(a.equals(b), false);
	assert.strictEqual(a.parent.equals(a.parent), true);
});

it("matches :scope as the element itself", () => {
	const p = new Soup("<div><p>x</p></div>").find("p");
	assert.strictEqual(p.matches(":scope"), true);
	assert.strictEqual(p.matches(":scope > p"), false);
});
