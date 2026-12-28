/**
 * `Soup.fromBytes` owns its input before it parses: option getters run JavaScript, which must
 * not be able to detach or move the memory that is being read.
 */

const assert = require("node:assert");
const { describe, it } = require("node:test");

const { Soup } = require("..");

/** A buffer of its own, so that its memory can be transferred away. */
function detachableBuffer(text) {
	const data = Buffer.from(new ArrayBuffer(text.length));
	data.write(text);
	return data;
}

describe("Soup.fromBytes with a getter that detaches the input", () => {
	for (const [argument, call] of [
		["options", (data, getter) => Soup.fromBytes(data, getter("encoding"))],
		["config", (data, getter) => Soup.fromBytes(data, null, getter("maxDepth"))],
	]) {
		it(`does not read the memory detached by a getter of ${argument}`, () => {
			const data = detachableBuffer("<p>secret</p>");
			let kept;
			const getter = (key) =>
				Object.defineProperty({}, key, {
					get() {
						const { buffer } = data;
						kept = structuredClone(buffer, { transfer: [buffer] });
						return undefined;
					},
				});

			const soup = call(data, getter);

			assert.strictEqual(kept.byteLength, 13);
			assert.strictEqual(soup.text, "");
		});
	}
});
