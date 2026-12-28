/** Acceptance tests for #364 in Node.js: byte input. */

const { it } = require("node:test");
const assert = require("node:assert");

const { Soup } = require("..");

// windows-1251 bytes of "<h1>Привет</h1>"
const BODY = Buffer.from("3c68313ecff0e8e2e5f23c2f68313e", "hex");

it("fromBytes decodes by meta, label and fallback and reports which", () => {
	const meta = Buffer.concat([Buffer.from('<meta charset="windows-1251">'), BODY]);
	for (const [data, options, source] of [
		[meta, undefined, "meta"],
		[BODY, { encoding: "windows-1251" }, "caller"],
		[BODY, { fallback: "windows-1251" }, "fallback"],
	]) {
		const soup = Soup.fromBytes(data, options);
		assert.strictEqual(soup.find("h1").text, "Привет");
		assert.deepStrictEqual(
			{ ...soup.encoding },
			{ name: "windows-1251", source, hadReplacements: false },
		);
	}
});

it("string input has no encoding and fromBytes takes a config", () => {
	assert.strictEqual(new Soup("<p>x</p>").encoding, null);
	assert.throws(() => Soup.fromBytes(Buffer.from("<div><div><div>"), undefined, { maxDepth: 2 }));
});
