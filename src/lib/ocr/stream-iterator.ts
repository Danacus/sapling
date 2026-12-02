// pdf.js 6 does `for await (… of readableStream)` (text content on the page,
// FlateDecode in its worker). The older WebKitGTK the AppImage bundles
// has no async iteration on ReadableStream and throws "undefined is not a function".
const proto = ReadableStream.prototype as unknown as Record<symbol, unknown>;
if (!proto[Symbol.asyncIterator]) {
	proto[Symbol.asyncIterator] = async function* (this: ReadableStream) {
		const reader = this.getReader();
		try {
			for (;;) {
				const { done, value } = await reader.read();
				if (done) return;
				yield value;
			}
		} finally {
			reader.releaseLock();
		}
	};
}

export {};
