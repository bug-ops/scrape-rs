/** Acceptance tests for #365 in Node.js: separator and strip options. */

const { it } = require("node:test");
const assert = require("node:assert");

const { Soup } = require("..");

it("getText joins and strips pieces on Soup and Tag", () => {
	const soup = new Soup("<ul>\n <li> one <b>x</b></li>\n <li></li>\n</ul>");
	const ul = soup.find("ul");

	for (const target of [soup, ul]) {
		assert.strictEqual(target.getText({ separator: "|", strip: true }), "one|x");
	}
	assert.strictEqual(ul.getText({ separator: "|" }), " one |x");
	assert.strictEqual(ul.getText({ strip: true }), "onex");
	assert.strictEqual(ul.getText(), ul.text);
	assert.strictEqual(ul.getText({}), ul.text);
});
