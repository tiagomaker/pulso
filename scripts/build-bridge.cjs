const { spawnSync } = require('node:child_process');
const { mkdirSync } = require('node:fs');
const { join } = require('node:path');

const root = join(__dirname, '..');
const targets = process.argv.slice(2);
if (targets.length === 0) targets.push(`${process.platform}-${process.arch}`);

for (const target of targets) {
  const [platform, arch] = target.split('-');
  const goos = { linux: 'linux', win32: 'windows', darwin: 'darwin' }[platform];
  const goarch = { x64: 'amd64', arm64: 'arm64' }[arch];
  if (!goos || !goarch) throw new Error(`Invalid platform (${target}).`);

  const directory = join(root, '.build', target);
  const output = join(directory, platform === 'win32' ? 'pulso-bridge.exe' : 'pulso-bridge');
  mkdirSync(directory, { recursive: true });
  const result = spawnSync('go', ['build', '-trimpath', '-ldflags=-s -w', '-o', output, '.'], {
    cwd: join(root, 'bridge'),
    env: { ...process.env, GOOS: goos, GOARCH: goarch, CGO_ENABLED: '0' },
    stdio: 'inherit',
  });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}
