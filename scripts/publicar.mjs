// Monta uma versão e, com --enviar, publica no GitHub. Os apps instalados se atualizam a partir dela.
// Uso: node scripts/publicar.mjs [--sem-montar] [--enviar]
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = 'LucianoBarral/Stream-Deck-Virtual';
const args = new Set(process.argv.slice(2));
const read = (path) => readFileSync(join(root, path), 'utf8');
const run = (cmd, params, options = {}) => execFileSync(cmd, params, { cwd: root, stdio: 'inherit', ...options });
const stop = (why) => { console.error(why); process.exit(1); };

const version = JSON.parse(read('package.json')).version;
const gradle = read('android/app/build.gradle.kts');
const android = gradle.match(/versionName = "([^"]+)"/)[1];
const versionCode = +gradle.match(/versionCode = (\d+)/)[1];
if (JSON.parse(read('crates/deck-app/tauri.conf.json')).version !== version || !read('Cargo.toml').includes(`version = "${version}"`))
  stop('Cargo.toml, package.json e tauri.conf.json precisam ter a mesma versão.');
const notes = read('CHANGELOG.md').split(/^## /m).find((part) => part.startsWith(version + ' '))?.split('\n').slice(1).join('\n').trim();
if (!notes) stop(`Escreva as novidades da ${version} no CHANGELOG.md.`);

const key = join(homedir(), '.streamdeck-virtual', 'atualizacao.key');
if (!args.has('--sem-montar')) {
  if (!existsSync(key)) stop(`Falta a chave de atualização: ${key}`);
  const env = {
    ...process.env, TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, 'utf8'), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '',
    // Sem isto, o programa guardaria o nome de usuário deste PC nos caminhos das bibliotecas.
    RUSTFLAGS: `--remap-path-prefix=${join(homedir(), '.cargo')}=cargo`,
  };
  run(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'build', '--config', '{"bundle":{"createUpdaterArtifacts":true}}'], { env });
  run('cmd', ['/c', join(root, 'android', 'gradlew.bat'), 'assembleRelease', '-q'], { cwd: join(root, 'android') });
}

const apkInfo = JSON.parse(read('android/app/build/outputs/apk/release/output-metadata.json')).elements[0];
if (apkInfo.versionCode !== versionCode || apkInfo.versionName !== android) stop(`O APK montado é da ${apkInfo.versionName}. Monte sem --sem-montar.`);

const out = join(root, 'entrega', version);
mkdirSync(out, { recursive: true });
const setup = `Stream-Deck-Virtual-${version}-instalador.exe`, apk = `Stream-Deck-Virtual-${android}.apk`;
const built = join(root, 'target/release/bundle/nsis', `Stream Deck Virtual_${version}_x64-setup.exe`);
copyFileSync(built, join(out, setup));
copyFileSync(join(root, 'android/app/build/outputs/apk/release/app-release.apk'), join(out, apk));
if (/Users[\\/]/.test(readFileSync(join(root, 'target/release/deck-app.exe'), 'latin1'))) stop('O programa guarda um caminho pessoal. Monte sem --sem-montar.');

const sha = (name) => createHash('sha256').update(readFileSync(join(out, name))).digest('hex');
const url = (name) => `https://github.com/${repo}/releases/download/v${version}/${name}`;
const save = (name, data) => writeFileSync(join(out, name), data);
save('latest.json', JSON.stringify({
  version, notes, pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': { signature: readFileSync(built + '.sig', 'utf8').trim(), url: url(setup) } },
}, null, 2));
save('android.json', JSON.stringify({ versionCode, version: android, url: url(apk), sha256: sha(apk) }, null, 2));
save('notas.md', `**Já usa o app?** Ele se atualiza sozinho a partir da 1.4.0.

| Arquivo | Para |
|---|---|
| **${setup}** | Windows 10 ou 11 |
| **${apk}** | Android 8 ou mais novo (opcional) |

O instalador não tem assinatura digital paga. Se o Windows avisar, clique em **Mais informações** e **Executar assim mesmo**. Veja o [guia de instalação](https://github.com/${repo}/blob/main/docs/instalacao.md).

## Novidades

${notes}

## SHA-256

\`\`\`text
${sha(setup)}  ${setup}
${sha(apk)}  ${apk}
\`\`\`

Os arquivos \`.json\` são lidos pelos apps para achar a versão nova.
`);
const badge = 'docs/imagens/selos/versao.svg';
writeFileSync(join(root, badge), read(badge).replace(/\d+\.\d+\.\d+/g, version));
console.log(`Pronto em entrega/${version}`);

if (args.has('--enviar')) {
  const git = (...p) => execFileSync('git', p, { cwd: root, encoding: 'utf8' }).trim();
  if (git('status', '--porcelain')) stop('Há mudanças sem commit. Faça o commit e o push antes de enviar.');
  git('fetch', 'origin', 'main');
  if (git('rev-parse', 'HEAD') !== git('rev-parse', 'origin/main')) stop('O GitHub não tem este commit. Faça o push antes de enviar.');
  const files = [setup, apk, 'latest.json', 'android.json'].map((name) => join(out, name));
  run('gh', ['release', 'create', `v${version}`, ...files, '-R', repo, '--target', git('rev-parse', 'HEAD'), '--title', `Stream Deck Virtual ${version}`, '--notes-file', join(out, 'notas.md')]);
}
