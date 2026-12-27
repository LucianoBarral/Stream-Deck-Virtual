import '@fontsource/barlow/latin-400.css';
import '@fontsource/barlow/latin-600.css';
import '@fontsource/barlow-semi-condensed/latin-600.css';
import './tokens.css';
import './app.css';
import { mount } from 'svelte';
import { api } from './lib/api.js';

// Cada janela carrega só o próprio código: o deck não paga pelo editor.
const view = new URLSearchParams(location.search).get('view');
const [{ default: View }, initial] = await Promise.all([
  view === 'deck' ? import('./Deck.svelte') : import('./Editor.svelte'),
  api.state(),
]);
document.addEventListener('contextmenu', (e) => e.target.closest('input, textarea') || e.preventDefault());
mount(View, { target: document.getElementById('app'), props: { initial } });
