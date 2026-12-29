/** Acceptance tests for #342, #351, #368, #369, #387, #404 and #406 in Node.js. */

const { describe, it } = require("node:test");
const assert = require("node:assert");

const { Soup, CompiledSelector, parseBatch } = require("..");

const LIST = "<ul><li>1</li><li>2</li><li>3</li></ul>";
const texts = (tags) => tags.map((tag) => tag.text);

describe("batch 342", () => {
	it("returns the counted items for :nth-child", () => {
		const soup = new Soup(LIST);
		assert.deepStrictEqual(texts(soup.findAll("li:nth-child(odd)")), ["1", "3"]);
	});

	it("binds :scope to the start element", () => {
		const div = new Soup("<div><p>a</p><section><p>b</p></section></div>").find("div");
		assert.deepStrictEqual(texts(div.findAll(":scope > p")), ["a"]);
	});

	it("lists attributes in source order, integer-like names first", () => {
		const a = new Soup('<a z="1" b="2" 2="x" m="3" 1="y">l</a>').find("a");
		assert.deepStrictEqual(Object.keys(a.attrs), ["1", "2", "z", "b", "m"]);
	});

	it("rejects a maxDepth outside u32 integers", () => {
		for (const maxDepth of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 32, 2 ** 32 + 1]) {
			assert.throws(() => new Soup("<p>x", { maxDepth }), `constructor ${maxDepth}`);
			assert.throws(() => Soup.parseFragment("<p>x", "div", { maxDepth }), `fragment ${maxDepth}`);
			assert.throws(() => parseBatch(["<p>x"], { maxDepth }), `batch ${maxDepth}`);
		}
	});

	it("accepts the ends of the maxDepth range", () => {
		assert.strictEqual(new Soup("<p>x</p>", { maxDepth: 2 ** 32 - 1 }).find("p").text, "x");
		assert.throws(() => new Soup("<p>x", { maxDepth: 0 }), /depth/);
	});

	it("rejects a config that is not an object", () => {
		for (const config of [5, "x", true]) {
			assert.throws(() => new Soup("<p>x", config), `config ${config}`);
		}
	});

	it("compares elements with equals", () => {
		const soup = new Soup(LIST);
		const first = soup.find("li");
		const again = soup.findAll("li")[0];
		assert.strictEqual(first.equals(again), true);
		assert.strictEqual(again.equals(first), true);
		assert.strictEqual(first.equals(first), true);
		assert.strictEqual(first.equals(soup.findAll("li")[1]), false);
		assert.strictEqual(first.equals(new Soup(LIST).find("li")), false);
	});

	it("tests an element against a selector", () => {
		const li = new Soup(LIST).findAll("li")[1];
		for (const [selector, expected] of [
			["li", true],
			["ul > li:nth-child(2)", true],
			["p", false],
		]) {
			assert.strictEqual(li.matches(selector), expected, selector);
			assert.strictEqual(li.matchesCompiled(CompiledSelector.compile(selector)), expected);
		}
		assert.throws(() => li.matches("li["), { code: "InvalidArg" });
	});

	it("reports the core text for an invalid selector", () => {
		const soup = new Soup("<p>x</p>");
		for (const call of [
			() => soup.find("div["),
			() => soup.find("p").closest("div["),
			() => CompiledSelector.compile("div["),
		]) {
			assert.throws(call, {
				code: "InvalidArg",
				message: /^invalid selector at line 1, column 4: ./,
			});
		}
	});
});
