import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: '127.0.0.1' },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: { target: 'es2022' },
  // Full-app UI tests take several seconds on 2-core CI runners, and much
  // longer on a computer that is busy with other work; the defaults (5 s for a
  // test, 10 s for a hook) made them fail by chance there. These are limits, not
  // waits: a passing test takes no longer, only a hanging one is reported later.
  // A test's limit leaves room for several of its waits (src/test-setup.ts). Only test files under src/ are
  // collected. Since Vitest 4, restoreMocks only restores vi.spyOn spies;
  // mockReset also resets every vi.fn() before each test, as restoreMocks
  // alone did before.
  test: { environment: 'jsdom', setupFiles: './src/test-setup.ts', restoreMocks: true, mockReset: true, testTimeout: 120000, hookTimeout: 60000, include: ['src/**/*.test.{ts,tsx}'] },
});
