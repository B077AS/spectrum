// Sets the app version everywhere from one value (the release tag): node tools/set-version.mjs 1.2.3
// Windows file properties need digits only, so a pre-release suffix (1.2.3-beta.1) is kept for the
// installer and updater, and Tauri derives the numeric file version itself.
import { readFileSync, writeFileSync } from 'node:fs';

const version = (process.argv[2] || '').replace(/^v/, '');
if (!/^\d+\.\d+\.\d+([-+][0-9A-Za-z.-]+)?$/.test(version)) {
  console.error('Usage: node tools/set-version.mjs <version>   (for example 1.2.3 or v1.2.3)');
  process.exit(1);
}

const conf = 'src-tauri/tauri.conf.json';
const json = JSON.parse(readFileSync(conf, 'utf8'));
json.version = version;
writeFileSync(conf, JSON.stringify(json, null, 2) + '\n');

const cargo = 'src-tauri/Cargo.toml';
const toml = readFileSync(cargo, 'utf8');
const next = toml.replace(/^version = ".*"$/m, `version = "${version}"`);
if (next === toml && !toml.includes(`version = "${version}"`)) {
  console.error('Could not find the version line in Cargo.toml');
  process.exit(1);
}
writeFileSync(cargo, next);

const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
pkg.version = version;
writeFileSync('package.json', JSON.stringify(pkg, null, 2) + '\n');
console.log('Version set to ' + version);
