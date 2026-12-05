$ErrorActionPreference = 'Stop'
if ($env:PREVIOUS_TAG -notmatch '^v\d+\.\d+\.\d+(?:-[0-9A-Za-z]+(?:[.-][0-9A-Za-z]+)*)?$') { throw 'Invalid previous release tag.' }
$manifest = Get-Content -Raw -LiteralPath decrypter/Cargo.toml
if ($manifest -notmatch '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?)"\s*$') {
    throw 'Could not read the RM Export Viewer package version.'
}
$name = "roblox-manager-export-viewer-v$($Matches[1])-windows-x64.exe"
$directory = 'viewer-artifact'
New-Item -ItemType Directory -Force -Path $directory | Out-Null

# any failure here falls back to building from source
function Use-SourceBuild([string]$reason) {
    Write-Host "::warning::$reason Building the Export Viewer from source instead."
    Remove-Item -Recurse -Force -LiteralPath $directory
    'reused=false' | Add-Content -LiteralPath $env:GITHUB_OUTPUT -Encoding utf8
    $global:LASTEXITCODE = 0
}

gh release download $env:PREVIOUS_TAG --repo $env:REPO --pattern $name --dir $directory
if ($LASTEXITCODE -ne 0) {
    Use-SourceBuild "$env:PREVIOUS_TAG has no downloadable $name."
    return
}

gh attestation verify "$directory/$name" --repo $env:REPO --signer-workflow "$env:REPO/.github/workflows/release.yml" --deny-self-hosted-runners
if ($LASTEXITCODE -ne 0) {
    Use-SourceBuild "$name from $env:PREVIOUS_TAG failed provenance verification."
    return
}

Move-Item -LiteralPath "$directory/$name" -Destination "$directory/export-viewer.exe"
'reused=true' | Add-Content -LiteralPath $env:GITHUB_OUTPUT -Encoding utf8
"Export Viewer unchanged: reused ``$name`` from $env:PREVIOUS_TAG." | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Encoding utf8
$global:LASTEXITCODE = 0
