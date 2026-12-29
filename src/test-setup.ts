import '@testing-library/jest-dom/vitest';
import { cleanup, configure } from '@testing-library/react';
import { afterEach, beforeEach } from 'vitest';
import { forgetExtrasTabs } from './extras/extrasTabs';
afterEach(cleanup);
// Tests start as a returning user; the first-start guide has its own test.
// App tests run in Expert mode (every page visible); Simple mode has its own tests.
// Explanations stay Full (as in Simple), so tests read every explanation; Short has its own tests.
beforeEach(() => { forgetExtrasTabs(); try { localStorage.setItem('dmb.setupGuideSeen', '1'); localStorage.setItem('dmb.uiMode', 'expert'); localStorage.setItem('dmb.explanations', 'full'); } catch { /* no storage */ } });
// As in WebView2 159: what scrolls returns a Promise (the types say nothing), so code that hands it on, as an effect's clean-up, fails here too.
// Before each test, as some tests take their own away again.
const scrolls = () => Promise.resolve();
beforeEach(() => {
  if (typeof Element === 'undefined') return;
  for (const name of ['scrollIntoView', 'scrollTo', 'scrollBy', 'scroll']) Object.defineProperty(Element.prototype, name, { configurable: true, writable: true, value: scrolls });
  for (const name of ['scrollTo', 'scrollBy', 'scroll']) Object.defineProperty(window, name, { configurable: true, writable: true, value: scrolls });
});
// Slow CI machines and busy computers need longer than the 1 s default for findBy/waitFor. They
// return as soon as what they wait for is there, so only a failing test takes longer.
configure({ asyncUtilTimeout: 20000 });
class ResizeObserverStub { observe() {} unobserve() {} disconnect() {} }
globalThis.ResizeObserver = ResizeObserverStub;
// jsdom has no layout engine; hit testing is provided explicitly by drop tests.
if(typeof document!=='undefined')Object.defineProperty(document, 'elementFromPoint', { configurable:true, writable:true, value: () => null });
