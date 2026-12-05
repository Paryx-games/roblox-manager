$ErrorActionPreference = 'Stop'
if ($env:RELEASE_TAG -notmatch '^v\d+\.\d+\.\d+(?:-[0-9A-Za-z]+(?:[.-][0-9A-Za-z]+)*)?$') { throw 'Invalid release tag.' }
$sha = git rev-parse "refs/tags/$($env:RELEASE_TAG)^{commit}"
if ($LASTEXITCODE -ne 0 -or -not $sha) { throw "Could not resolve $env:RELEASE_TAG to a commit." }
git fetch --no-tags origin '+refs/heads/main:refs/remotes/origin/main'
if ($LASTEXITCODE -ne 0) { throw 'Could not fetch origin/main.' }
git merge-base --is-ancestor $sha origin/main
if ($LASTEXITCODE -ne 0) {
    Write-Host "::error::$env:RELEASE_TAG is not on main"
    throw 'Release commit is not on main.'
}
$arguments = @('describe', '--tags', '--abbrev=0', '--match', 'v*', '--exclude', $env:RELEASE_TAG)
if (-not $env:RELEASE_TAG.Contains('-')) { $arguments += @('--exclude', '*-*') }
$previous = git @arguments $sha 2>$null
if ($LASTEXITCODE -ne 0) { $previous = '' }
$viewerChanged = $true
if ($previous) {
    # the viewer compiles ram_core too, so both count as its source
    $inputs = @('decrypter', 'ram_core', 'rust-toolchain.toml', 'Cargo.toml', ':(exclude)ram_core/tests', ':(exclude)decrypter/CHANGELOG.md')
    $changed = @(git diff --name-only --no-renames "$previous" $sha -- @inputs)
    if ($LASTEXITCODE -ne 0) { throw 'Could not compare the Export Viewer with the previous release.' }
    # every release rewrites these version lines, which alone must not force a rebuild
    $versionLines = @{
        'Cargo.toml'           = '(?m)^(version\s*=\s*)"[^"]*"'
        'decrypter/Cargo.lock' = '(name = "ram_core"\nversion = )"[^"]*"'
    }
    $viewerChanged = $false
    foreach ($file in $changed) {
        if ($versionLines.ContainsKey($file)) {
            $sides = foreach ($revision in @($previous, $sha)) {
                $text = (git show "${revision}:$file" 2>$null) -join "`n"
                if ($LASTEXITCODE -ne 0) { $text = "missing at $revision" }
                $text -replace $versionLines[$file], '$1""'
            }
            if ($sides[0] -ceq $sides[1]) { continue }
        }
        Write-Host "Export Viewer input changed since ${previous}: $file"
        $viewerChanged = $true
        break
    }
}
$prerelease = $env:RELEASE_TAG.Contains('-')
@(
    "sha=$sha"
    "previous=$previous"
    "viewer_changed=$($viewerChanged.ToString().ToLowerInvariant())"
    "prerelease=$($prerelease.ToString().ToLowerInvariant())"
    "make_latest=$(((-not $prerelease).ToString()).ToLowerInvariant())"
) | Add-Content -LiteralPath $env:GITHUB_OUTPUT -Encoding utf8
$global:LASTEXITCODE = 0
