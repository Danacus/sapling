// pdf.js 6 iterates ReadableStreams, which the AppImage's older WebKitGTK cannot do.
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
