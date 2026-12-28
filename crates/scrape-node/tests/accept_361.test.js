/** Acceptance tests for #361: promise-returning parse functions. */

const { describe, it } = require("node:test");
const assert = require("node:assert");
const { mkdtempSync, writeFileSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");

const { Soup, parseBatchAsync } = require("..");

const HTML = "<div><p>a</p></div>";

describe("async parsing", () => {
	it("parseAsync and fromFileAsync resolve to what the sync calls return", async () => {
		const file = join(mkdtempSync(join(tmpdir(), "scrape-")), "a.html");
		writeFileSync(file, HTML);

		const parsed = Soup.parseAsync(HTML);
		const read = Soup.fromFileAsync(file);

		assert.ok(parsed instanceof Promise && read instanceof Promise);
		assert.strictEqual((await parsed).toHtml(), new Soup(HTML).toHtml());
		assert.strictEqual((await read).toHtml(), Soup.fromFile(file).toHtml());
	});

	it("parseBatchAsync keeps the order of the documents", async () => {
		const soups = await parseBatchAsync(["<p>1</p>", "<p>2</p>", "<p>3</p>"]);

		assert.deepStrictEqual(
			soups.map((soup) => soup.find("p").text),
			["1", "2", "3"],
		);
	});

	it("rejects parse and file errors", async () => {
		const config = { maxDepth: 2 };
		const deep = "<div><div><div>";

		await assert.rejects(Soup.parseAsync(deep, config), /depth/);
		await assert.rejects(parseBatchAsync([deep], config), /depth/);
		await assert.rejects(Soup.fromFileAsync(join(tmpdir(), "missing-scrape-file.html")));
	});
});
