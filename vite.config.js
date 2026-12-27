import { svelte } from '@sveltejs/vite-plugin-svelte';

export default {
  root: 'ui',
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5199, strictPort: true },
  build: { outDir: '../dist', emptyOutDir: true, target: 'edge120' },
};
