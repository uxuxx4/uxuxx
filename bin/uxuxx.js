#!/usr/bin/env node
const fs = require('fs'), os = require('os'), path = require('path'), cp = require('child_process'), https = require('https');

const repo = process.env.UXUXX_REPO || 'uxuxx4/uxuxx';
const home = process.env.XDG_CACHE_HOME || path.join(os.homedir(), '.cache');
const dir = path.join(home, 'uxuxx');
const bin = path.join(dir, process.platform === 'win32' ? 'uxuxx.exe' : 'uxuxx');

function target() {
  if (process.platform === 'win32' && process.arch === 'x64') return 'x86_64-pc-windows-msvc.zip';
  if (process.platform === 'darwin' && process.arch === 'x64') return 'x86_64-apple-darwin.tar.gz';
  if (process.platform === 'darwin' && process.arch === 'arm64') return 'aarch64-apple-darwin.tar.gz';
  if (process.platform === 'linux' && process.arch === 'x64') return 'x86_64-unknown-linux-musl.tar.gz';
  if (process.platform === 'linux' && process.arch === 'arm64') return 'aarch64-unknown-linux-musl.tar.gz';
  throw new Error(`unsupported platform: ${process.platform}/${process.arch}`);
}
function get(url) { return new Promise((resolve, reject) => https.get(url, {headers:{'user-agent':'uxuxx-npm'}}, r => {
  if (r.statusCode >= 300 && r.statusCode < 400) return resolve(get(r.headers.location));
  if (r.statusCode !== 200) return reject(new Error(`download failed: ${r.statusCode}`));
  const b=[]; r.on('data', x=>b.push(x)); r.on('end',()=>resolve(Buffer.concat(b)));
}).on('error', reject)); }
async function main() {
  if (!fs.existsSync(bin)) {
    const asset = 'uxuxx-' + target(), data = await get(`https://github.com/${repo}/releases/latest/download/${asset}`);
    fs.mkdirSync(dir, {recursive:true});
    const archive = path.join(dir, asset); fs.writeFileSync(archive, data);
    if (asset.endsWith('.zip')) cp.execFileSync('powershell', ['-NoProfile','-Command', `Expand-Archive -Force '${archive}' '${dir}'`]);
    else cp.execFileSync('tar', ['-xzf', archive, '-C', dir]);
    fs.chmodSync(bin, 0o755);
  }
  cp.spawnSync(bin, process.argv.slice(2), {stdio:'inherit'});
}
main().catch(e => { console.error('uxuxx:', e.message); process.exit(1); });
