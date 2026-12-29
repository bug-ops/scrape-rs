/** Shared text, byte and selector cases in Node.js (#363, #364, #365, #370, #371). */

const { it } = require("node:test");
const assert = require("node:assert");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

const { Soup } = require("..");

const FILES = ["io_cases.json", "io_cases_holdout.json"].map((name) =>
	JSON.parse(readFileSync(join(__dirname, "../../../tests/shared", name), "utf8")),
);
const CASES = Object.fromEntries(
	["text", "bytes", "select"].map((section) => [section, FILES.flatMap((file) => file[section])]),
);

for (const c of CASES.text) {
	it(`text case ${c.id}`, () => {
		const soup = new Soup(c.html, { includeComments: c.include_comments });
		const target = c.selector === null ? soup : soup.find(c.selector);

		assert.strictEqual(target.getText({ separator: c.separator, strip: c.strip }), c.expected);
	});
}

for (const c of CASES.bytes) {
	it(`byte case ${c.id}`, () => {
		const options = {};
		if (c.label !== null) options.encoding = c.label;
		if (c.fallback !== null) options.fallback = c.fallback;
		const data = Uint8Array.from(c.hex.match(/../g), (pair) => Number.parseInt(pair, 16));

		const soup = Soup.fromBytes(Buffer.from(data), options);
		const { name, source, hadReplacements } = soup.encoding;

		assert.deepStrictEqual(
			{ text: soup.text, encoding: name, source, had_replacements: hadReplacements },
			c.expected,
		);
	});
}

for (const c of CASES.select) {
	it(`select case ${c.id}`, () => {
		const soup = new Soup(c.html);

		if (c.expected === null) {
			assert.throws(() => soup.findAll(c.selector));
		} else {
			assert.deepStrictEqual(
				soup.findAll(c.selector).map((tag) => tag.get("id")),
				c.expected,
			);
		}
	});
}
