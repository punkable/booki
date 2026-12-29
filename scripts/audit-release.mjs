/* Read-only release audit. Downloads only to the explicitly supplied directory. */
import { execFileSync } from 'node:child_process';
import { readFileSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { verifyUpdate } from './verify-update.mjs';
const repo = 'punkable/booki';
const release = JSON.parse(execFileSync('gh', ['api', `repos/${repo}/releases/latest`], { encoding: 'utf8' }));
const directory = process.argv[2];
if (!directory) throw new Error('Usage: node scripts/audit-release.mjs <download-directory>');
const out = resolve(directory); mkdirSync(out, { recursive: true });
if (release.draft || release.prerelease) throw new Error('Latest release is not a public stable release.');
const version = release.tag_name.replace(/^v/, '');
const expected = ['latest.json', `Booki_${version}_x64-setup.exe`, `Booki_${version}_x64-setup.exe.sig`, `Booki_${version}_arm64-setup.exe`, `Booki_${version}_arm64-setup.exe.sig`];
for (const name of expected) if (!release.assets.some((asset) => asset.name === name)) throw new Error(`Missing ${name}`);
// As anybody downloads them, with no account.
for (const name of expected) execFileSync('curl', ['-fsSL', '--retry', '3', '-o', join(out, name), `https://github.com/${repo}/releases/download/${release.tag_name}/${name}`], { stdio: 'inherit' });
for (const name of expected) {
  const asset = release.assets.find((item) => item.name === name);
  const bytes = readFileSync(join(out, name));
  if (bytes.length !== asset.size) throw new Error(`Size mismatch: ${name}`);
  if (asset.digest && asset.digest !== `sha256:${createHash('sha256').update(bytes).digest('hex')}`) throw new Error(`Digest mismatch: ${name}`);
}
const manifest = JSON.parse(readFileSync(join(out, 'latest.json'), 'utf8'));
if (manifest.version !== version || !Number.isFinite(Date.parse(manifest.pub_date))) throw new Error('Invalid updater manifest version/date');
for (const [platform, arch] of [['windows-x86_64', 'x64'], ['windows-aarch64', 'arm64']]) {
  const name = `Booki_${version}_${arch}-setup.exe`;
  const entry = manifest.platforms?.[platform];
  if (entry?.url !== `https://github.com/${repo}/releases/download/${release.tag_name}/${name}`) throw new Error(`Wrong updater URL for ${platform}`);
  const encoded = readFileSync(join(out, `${name}.sig`), 'utf8').trim();
  if (entry.signature !== encoded) throw new Error(`Manifest signature differs: ${platform}`);
  const bytes = readFileSync(join(out, name));
  verifyUpdate(bytes, encoded, platform);
  // NSIS uses an x86 bootstrap executable even for x64/ARM64 payloads.
  // Its PE header cannot prove the architecture of the embedded application.
  const pe = bytes.readUInt32LE(0x3c);
  if (bytes.subarray(0, 2).toString() !== 'MZ' || bytes.subarray(pe, pe + 4).toString() !== 'PE\0\0' || ![0x14c, 0x8664, 0xaa64].includes(bytes.readUInt16LE(pe + 4))) throw new Error(`Invalid NSIS executable: ${platform}`);
  console.log(`${platform}: digest, updater signature and NSIS executable OK`);
}
console.log(`${release.tag_name}: all the release assets and updater manifest verified. This does not execute Windows installers or verify Authenticode.`);
