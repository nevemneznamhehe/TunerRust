import { createHash } from 'node:crypto';
import { chmod, mkdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const releaseTag = '2026.12.12';
const releaseBase = `https://github.com/yt-dlp/yt-dlp/releases/download/${releaseTag}`;
const appRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const binaryDirectory = path.join(appRoot, 'src-tauri', 'resources', 'bin');

function getAssetName() {
  if (process.platform === 'win32' && process.arch === 'x64') return 'yt-dlp.exe';
  if (process.platform === 'win32' && process.arch === 'arm64') return 'yt-dlp_arm64.exe';
  if (process.platform === 'linux' && process.arch === 'x64') return 'yt-dlp_linux';
  if (process.platform === 'linux' && process.arch === 'arm64') return 'yt-dlp_linux_aarch64';
  throw new Error(`No bundled yt-dlp binary is available for ${process.platform}/${process.arch}.`);
}

async function fetchBytes(url) {
  const response = await fetch(url, { headers: { 'User-Agent': 'TuneRust build helper' } });
  if (!response.ok) {
    throw new Error(`Could not download yt-dlp asset (${response.status}): ${url}`);
  }
  return Buffer.from(await response.arrayBuffer());
}

async function main() {
  const assetName = getAssetName();
  const executableName = process.platform === 'win32' ? 'yt-dlp.exe' : 'yt-dlp';
  const executablePath = path.join(binaryDirectory, executableName);
  const versionPath = path.join(binaryDirectory, 'yt-dlp.version');

  try {
    const [installedVersion, expectedHash] = (await readFile(versionPath, 'utf8')).trim().split(/\s+/);
    const existingBinary = await readFile(executablePath);
    const actualHash = createHash('sha256').update(existingBinary).digest('hex');
    if (installedVersion === releaseTag && actualHash === expectedHash) {
      return;
    }
  } catch {
    // Download the pinned release when the app has no bundled copy yet.
  }

  const checksums = (await fetchBytes(`${releaseBase}/SHA2-256SUMS`)).toString('utf8');
  const checksumLine = checksums
    .split(/\r?\n/)
    .map((line) => line.trim().split(/\s+/))
    .find(([, name]) => name?.replace(/^\*/, '') === assetName);
  if (!checksumLine || !/^[a-f0-9]{64}$/i.test(checksumLine[0])) {
    throw new Error(`No SHA-256 checksum found for yt-dlp ${releaseTag} (${assetName}).`);
  }

  const binary = await fetchBytes(`${releaseBase}/${assetName}`);
  const actualHash = createHash('sha256').update(binary).digest('hex');
  if (actualHash !== checksumLine[0].toLowerCase()) {
    throw new Error(`SHA-256 verification failed for yt-dlp ${releaseTag} (${assetName}).`);
  }

  await mkdir(binaryDirectory, { recursive: true });
  const temporaryPath = `${executablePath}.download`;
  await writeFile(temporaryPath, binary);
  await rm(executablePath, { force: true });
  await rename(temporaryPath, executablePath);
  if (process.platform !== 'win32') {
    await chmod(executablePath, 0o755);
  }
  await writeFile(versionPath, `${releaseTag} ${actualHash}\n`);
  console.log(`Installed verified yt-dlp ${releaseTag} for ${process.platform}/${process.arch}.`);
}

main().catch((error) => {
  console.error(`Could not prepare yt-dlp: ${error.message}`);
  process.exitCode = 1;
});
