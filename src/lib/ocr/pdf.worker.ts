// pdf.js's worker behind the stream polyfill (`stream-iterator.ts`): imports
// evaluate in order, so the polyfill is in place before the worker starts.
import './stream-iterator';
import 'pdfjs-dist/build/pdf.worker.min.mjs';
