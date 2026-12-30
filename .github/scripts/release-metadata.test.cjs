const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync, spawnSync } = require('node:child_process');

test('metadata fetches main, excludes prereleases only for stable notes, and rejects off-main tags', t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'release-metadata-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const git = args => execFileSync('git', ['-c', 'tag.gpgSign=false', '-c', 'commit.gpgSign=false', ...args], { cwd: root, timeout: 15000, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  git(['init', '--quiet', '--initial-branch=main']);
  fs.mkdirSync(path.join(root, 'decrypter'));
  const commit = message => {
    fs.writeFileSync(path.join(root, 'fixture.txt'), message);
    git(['add', '.']);
    git(['-c', 'user.name=Release Test', '-c', 'user.email=release@example.invalid', 'commit', '--quiet', '-m', message]);
    return git(['rev-parse', 'HEAD']);
  };
  commit('stable'); git(['tag', 'v1.0.0']);
  commit('preview'); git(['tag', 'v1.1.0-beta.1']);
  fs.writeFileSync(path.join(root, 'decrypter/viewer.txt'), 'updated viewer');
  const sha = commit('release'); git(['tag', 'v1.1.0']); git(['tag', 'v1.1.0-rc.1']);
  git(['remote', 'add', 'origin', root]);
  const output = path.join(os.tmpdir(), path.basename(root) + '-output');
  t.after(() => fs.rmSync(output, { force: true }));
  const run = tag => {
    fs.writeFileSync(output, '');
    const result = spawnSync('pwsh', ['-NoProfile', '-File', path.resolve('scripts/resolve-release-metadata.ps1')], {
      cwd: root, env: { ...process.env, RELEASE_TAG: tag, GITHUB_OUTPUT: output }, encoding: 'utf8',
    });
    return { ...result, outputs: Object.fromEntries(fs.readFileSync(output, 'utf8').trim().split(/\r?\n/).map(line => line.split('='))) };
  };
  let result = run('v1.1.0-beta.1');
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.outputs, { sha: git(['rev-parse', 'v1.1.0-beta.1^{commit}']), previous: 'v1.0.0', viewer_changed: 'false', prerelease: 'true', make_latest: 'false' });
  result = run('v1.1.0');
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.outputs, { sha, previous: 'v1.0.0', viewer_changed: 'true', prerelease: 'false', make_latest: 'true' });
  git(['tag', '-d', 'v1.1.0']);
  result = run('v1.1.0-rc.1');
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.outputs, { sha, previous: 'v1.1.0-beta.1', viewer_changed: 'true', prerelease: 'true', make_latest: 'false' });
  git(['switch', '--quiet', '-c', 'side']);
  commit('off main'); git(['tag', 'v2.0.0']);
  result = run('v2.0.0');
  assert.notEqual(result.status, 0);
  assert.match(result.stdout + result.stderr, /::error::v2\.0\.0 is not on main/);
  result = run('v9.9.9');
  assert.notEqual(result.status, 0);
});

test('CI wait trusts only exact-SHA push/dispatch runs and preserves failed-versus-active decisions', async () => {
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8').replace(/\r\n/g, '\n');
  const block = workflow.split('  wait-for-ci:\n')[1].split('\n  build:')[0];
  const script = block.split('          script: |\n')[1].split('\n').map(line => line.startsWith('            ') ? line.slice(12) : line).join('\n');
  const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
  const evaluate = new AsyncFunction('github', 'context', 'core', 'process', 'setTimeout', script);
  const run = (batches, env = {}) => {
    let calls = 0;
    let failure;
    const messages = [];
    const github = { rest: { actions: { listWorkflowRuns: async request => {
      assert.equal(request.head_sha, 'validated');
      return { data: { workflow_runs: batches[Math.min(calls++, batches.length - 1)] } };
    } } } };
    const promise = evaluate(github, { repo: { owner: 'test', repo: 'release' } }, {
      info: message => messages.push(message), setFailed: message => { failure = message; },
    }, { env: { SHA: 'validated', ...env } }, resolve => resolve());
    return promise.then(() => ({ calls, failure, messages }));
  };
  const ci = (event, status, conclusion, head_sha = 'validated') => ({ event, status, conclusion, head_sha, html_url: 'https://example.invalid/run' });
  const failed = ci('push', 'completed', 'failure');
  let result = await run([[failed, ci('push', 'in_progress', null)], [ci('push', 'completed', 'success')]]);
  assert.equal(result.calls, 2); assert.equal(result.failure, undefined);
  result = await run([[failed]]);
  assert.equal(result.calls, 1); assert.match(result.failure, /does not have green CI/);
  result = await run([[ci('workflow_dispatch', 'completed', 'success')]]);
  assert.equal(result.failure, undefined);
  result = await run([[ci('pull_request', 'completed', 'success'), ci('push', 'completed', 'success', 'other')]]);
  assert.equal(result.calls, 120); assert.match(result.failure, /No successful ci.yml run/);
  // a workflow never waits for itself
  result = await run([[]], { GITHUB_WORKFLOW_REF: 'test/release/.github/workflows/ci.yml@refs/heads/main' });
  assert.equal(result.calls, 0); assert.equal(result.failure, undefined);
});

test('draft creation overlaps release notes and VirusTotal while publishing waits for both', () => {
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8').replace(/\r\n/g, '\n');
  const draft = workflow.split('  draft:\n')[1].split('\n  publish:')[0];
  const publish = workflow.split('  publish:\n')[1];
  const dependencies = block => block.match(/    needs:\n([\s\S]*?)\n\n    runs-on/)[1]
    .match(/- ([\w-]+)/g)
    .map(item => item.slice(2));

  assert.deepEqual(dependencies(draft), ['prepare', 'package']);
  assert.deepEqual(dependencies(publish), ['prepare', 'draft', 'metadata', 'virustotal']);
  assert.ok(draft.indexOf('Verify downloaded release packages') < draft.indexOf('Create draft release and upload assets'));
  assert.ok(publish.indexOf('Update draft release notes') < publish.indexOf('Publish release'));
});

test('release builds the Export Viewer beside the app and only reuses attested previous builds', () => {
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8').replace(/\r\n/g, '\n');
  const viewer = workflow.split('  viewer:\n')[1].split('\n  metadata:')[0];
  assert.match(viewer, /needs: \[prepare, wait-for-ci\]/);
  assert.match(viewer, /if: needs\.prepare\.outputs\.viewer_changed == 'false'/);
  assert.match(viewer, /if: steps\.reuse\.outputs\.reused != 'true'/);
  assert.doesNotMatch(workflow, /actions\/cache/);
  const script = fs.readFileSync('scripts/reuse-export-viewer.ps1', 'utf8');
  assert.match(script, /gh attestation verify .*--signer-workflow .*release\.yml/);
});

test('a release version bump alone does not mark the Export Viewer as changed', t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'viewer-inputs-'));
  const output = root + '-output';
  t.after(() => { fs.rmSync(root, { recursive: true, force: true }); fs.rmSync(output, { force: true }); });
  const git = args => execFileSync('git', ['-c', 'tag.gpgSign=false', '-c', 'commit.gpgSign=false', '-c', 'core.autocrlf=false', ...args], { cwd: root, timeout: 15000, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  const write = (file, text) => {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    fs.writeFileSync(path.join(root, file), text);
  };
  const files = (version, dependency = '1.0.0') => {
    write('Cargo.toml', `[workspace.package]\nversion = "${version}"\n`);
    write('decrypter/Cargo.lock', `[[package]]\nname = "csv"\nversion = "${dependency}"\n\n[[package]]\nname = "ram_core"\nversion = "${version}"\n`);
  };
  const release = tag => {
    git(['add', '.']);
    git(['-c', 'user.name=Release Test', '-c', 'user.email=release@example.invalid', 'commit', '--quiet', '--allow-empty', '-m', tag]);
    git(['tag', tag]);
    fs.writeFileSync(output, '');
    const result = spawnSync('pwsh', ['-NoProfile', '-File', path.resolve('scripts/resolve-release-metadata.ps1')], {
      cwd: root, env: { ...process.env, RELEASE_TAG: tag, GITHUB_OUTPUT: output }, encoding: 'utf8',
    });
    assert.equal(result.status, 0, result.stdout + result.stderr);
    return fs.readFileSync(output, 'utf8').match(/viewer_changed=(\w+)/)[1];
  };
  git(['init', '--quiet', '--initial-branch=main']);
  git(['remote', 'add', 'origin', root]);
  files('1.0.0');
  write('ram_core/src/lib.rs', 'first');
  assert.equal(release('v1.0.0'), 'true', 'the first release has nothing to reuse');
  files('1.0.1');
  write('ram_core/tests/store.rs', 'test only');
  write('decrypter/CHANGELOG.md', 'notes only');
  assert.equal(release('v1.0.1'), 'false');
  files('1.0.2', '1.1.0');
  assert.equal(release('v1.0.2'), 'true', 'a viewer dependency update');
  files('1.0.3', '1.1.0');
  write('ram_core/src/lib.rs', 'second');
  assert.equal(release('v1.0.3'), 'true', 'a core source change');
  files('1.0.4', '1.1.0');
  write('Cargo.toml', '[workspace.package]\nversion = "1.0.4"\n[workspace.dependencies]\n');
  assert.equal(release('v1.0.4'), 'true', 'a root manifest change beyond the version');
});

test('WinGet submission syncs its existing fork, forcing only after a failed sync, before publishing', () => {
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8').replace(/\r\n/g, '\n');
  const winget = workflow.split('  winget:\n')[1];
  const sync = winget.split('      - name: Sync WinGet fork\n')[1].split('\n      - name: Setup .NET 9')[0];

  assert.ok(winget.indexOf('Sync WinGet fork') < winget.indexOf('Update and submit WinGet manifest'));
  assert.match(sync, /GH_TOKEN: \$\{\{ secrets\.WINGET_CREATE_GITHUB_TOKEN \}\}/);
  assert.match(sync, /No existing WinGet fork found; wingetcreate will create one/);
  const commands = sync.split('\n').filter(line => line.includes('gh repo sync $fork'));
  assert.equal(commands.length, 2);
  for (const command of commands) assert.match(command, /--source microsoft\/winget-pkgs --branch master/);
  assert.doesNotMatch(commands[0], /--force/);
  assert.match(commands[1], /--force/);
  assert.ok(sync.indexOf('if ($syncExit -ne 0)') < sync.indexOf(commands[1]));
  assert.match(sync, /throw \$message/);
});

test('WinGet runs only a pinned, verified tool and scopes its token to the steps that use it', () => {
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8').replace(/\r\n/g, '\n');
  const winget = workflow.split('  winget:\n')[1];
  const [job, ...steps] = winget.split('\n      - name: ');
  assert.match(job, /environment: winget/);
  assert.doesNotMatch(job, /secrets\./);
  const holders = steps.filter(step => /\$\{\{ secrets\.WINGET_CREATE_GITHUB_TOKEN \}\}/.test(step)).map(step => step.split('\n')[0]);
  assert.deepEqual(holders, ['Sync WinGet fork', 'Update and submit WinGet manifest']);
  assert.doesNotMatch(winget, /aka\.ms|\/latest\//);
  assert.match(winget, /WINGETCREATE_SHA256: [a-f0-9]{64}\n/);
  assert.ok(winget.indexOf('failed SHA256 verification') < winget.indexOf('wingetcreate.exe update'));
});

test('publish integrity gate rejects checksum tampering and a different source commit', t => {
  const bash = process.platform === 'win32' ? path.join(process.env.ProgramFiles, 'Git/bin/bash.exe') : 'bash';
  if (process.platform === 'win32' && !fs.existsSync(bash)) { t.skip('Git Bash is unavailable'); return; }
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'release-integrity-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.mkdirSync(path.join(root, 'release'));
  const crypto = require('node:crypto');
  const checksum = text => crypto.createHash('sha256').update(text).digest('hex');
  fs.writeFileSync(path.join(root, 'release/app.exe'), 'Synthetic app');
  fs.writeFileSync(path.join(root, 'release/COMMIT.txt'), '\ufeffvalidated\r\n');
  const manifest = () => fs.writeFileSync(path.join(root, 'release/SHA256SUMS.txt'), `${checksum('Synthetic app')}  app.exe\n${checksum(fs.readFileSync(path.join(root, 'release/COMMIT.txt')))}  COMMIT.txt\n`);
  manifest();
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8').replace(/\r\n/g, '\n');
  const publish = workflow.split('  publish:\n')[1];
  const step = publish.split('      - name: Verify downloaded release packages\n')[1].split('      - name: Assemble release notes')[0];
  const script = step.split('        run: |\n')[1].split('\n').map(line => line.startsWith('          ') ? line.slice(10) : line).join('\n');
  const run = sha => spawnSync(bash, ['-c', script], { cwd: root, env: { ...process.env, RELEASE_SHA: sha }, encoding: 'utf8' });
  let result = run('validated');
  assert.equal(result.status, 0, result.stderr);
  result = run('other');
  assert.notEqual(result.status, 0);
  assert.match(result.stdout, /Artifact commit mismatch/);
  fs.writeFileSync(path.join(root, 'release/app.exe'), 'Tampered app');
  assert.notEqual(run('validated').status, 0);
  fs.writeFileSync(path.join(root, 'release/app.exe'), 'Synthetic app');
  fs.rmSync(path.join(root, 'release/COMMIT.txt'));
  assert.notEqual(run('validated').status, 0);
});
