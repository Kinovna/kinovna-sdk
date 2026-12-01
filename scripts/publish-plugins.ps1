# Release of plugins to the official catalog on GitHub (public repo Kinovna/kinovna-plugins):
# every plugin from plugins/ is built for Windows and Linux (cross-compiled via cargo-zigbuild,
# glibc 2.34 = Rocky/RHEL 9), packaged, uploaded as a GitHub Release <id>-v<version> and written to
# the catalog's index.json. A version that is already released is skipped (-Force releases it again).
# Servers with the catalog in Settings → Plugins install new versions with the "Update plugins" task.
# CI does the same after a push in the plugin repos (e.g. kinovna-plugins).
# -Root = root of the plugin repo (Cargo workspace, plugins/<id>, UI in plugins/<id>/ui-src).
#   <sdk>\scripts\publish-plugins.ps1 -Root . [-Plugins jellyfin,trakt] [-Force] [-Notes "What's new"]
# -Private = private catalog in a private repo (e.g. <owner>/<private-plugins>): no GitHub
# Releases, the packages are committed next to index.json on the branch -Branch (default
# `catalog`) with URLs relative to the index, so the access token in the catalog URL
# (https://x:<token>@raw.githubusercontent.com/<repo>/catalog/index.json) covers them too.
#   <sdk>\scripts\publish-plugins.ps1 -Root . -Repo <owner>/<private-plugins> -Private
# -Exclude = plugins of the repo that are not released to this catalog; for the official catalog
# the default is the comma-separated KINOVNA_PLUGINS_EXCLUDE environment variable.
param(
    [string]$Root = (Get-Location).Path,
    [string[]]$Plugins = @(),
    [string]$Repo = 'Kinovna/kinovna-plugins',
    [switch]$Private,
    [string]$Branch = '',
    [switch]$Force,
    [string]$Notes = '',
    [string[]]$Exclude = @()
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path $Root).Path
$out = Join-Path $root 'dist\publish'
if (-not $Branch) { $Branch = if ($Private) { 'catalog' } else { 'main' } }
$catalog = Join-Path $root "dist\catalog-$($Repo.Replace('/', '-'))-$Branch"
$linuxTarget = 'x86_64-unknown-linux-gnu'

function Step($text) { Write-Host "`n==> $text" -ForegroundColor Yellow }
function Fail($text) { Write-Host "`nERROR: $text" -ForegroundColor Red; exit 1 }
function Check($what) { if ($LASTEXITCODE -ne 0) { Fail $what } }

# gh and git (via `gh auth git-credential`) as the catalog owner: the active gh account is often
# a corporate one, which must not release to Kinovna/kinovna-plugins
$owner = $Repo.Split('/')[0]
$token = gh auth token -h github.com -u $owner 2>$null
if ($LASTEXITCODE -eq 0 -and $token) { $env:GH_TOKEN = $token.Trim() }
else { Write-Host "Warning: account $owner is not logged in to gh (gh auth login), the active account will be used." -ForegroundColor DarkYellow }

# tools for cross-compilation (zig from PyPI, no administrator rights)
$scripts = python -c "import sysconfig, os; print(sysconfig.get_path('scripts', f'{os.name}_user'))"
$env:PATH = "$scripts;$env:PATH"
if (-not (Get-Command cargo-zigbuild -ErrorAction SilentlyContinue)) {
    Step 'Installing cargo-zigbuild and zig'
    python -m pip install -q --user ziglang cargo-zigbuild; Check 'pip install failed'
}
rustup target add $linuxTarget | Out-Null

# tool for packages and the catalog (kinovna-plugin pack | catalog) from the SDK
$cli = 'kinovna-plugin'
if (-not (Get-Command $cli -ErrorAction SilentlyContinue)) {
    Step 'Installing kinovna-plugin (SDK)'
    cargo install -q --git https://github.com/Kinovna/kinovna-sdk kinovna-plugin-package; Check 'cargo install kinovna-plugin failed'
}

# plugins: all with a plugins/<id>/kinovna-plugin.json folder, or the selected ones
$all = Get-ChildItem (Join-Path $root 'plugins') -Directory |
    Where-Object { Test-Path (Join-Path $_.FullName 'kinovna-plugin.json') } |
    ForEach-Object { $_.Name }
if ($Plugins.Count -eq 0) { $Plugins = $all }
foreach ($p in $Plugins) { if ($all -notcontains $p) { Fail "unknown plugin $p" } }
if (-not $PSBoundParameters.ContainsKey('Exclude') -and $Repo -eq 'Kinovna/kinovna-plugins') {
    $userExclude = if ($env:KINOVNA_PLUGINS_EXCLUDE) { $env:KINOVNA_PLUGINS_EXCLUDE } else { [Environment]::GetEnvironmentVariable('KINOVNA_PLUGINS_EXCLUDE', 'User') }
    $Exclude = @("$userExclude" -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
}
foreach ($p in $Plugins | Where-Object { $_ -in $Exclude }) {
    Write-Host "   $p is excluded from $Repo, skipping" -ForegroundColor DarkGray
}
$Plugins = @($Plugins | Where-Object { $_ -notin $Exclude })

Step "Catalog $Repo ($Branch)"
if (-not (Test-Path (Join-Path $catalog '.git'))) {
    git clone -q "https://github.com/$Repo.git" $catalog; Check 'git clone of the catalog failed'
}
git -C $catalog fetch -q origin; Check 'git fetch of the catalog failed'
git -C $catalog rev-parse -q --verify "origin/$Branch" *> $null
if ($LASTEXITCODE -eq 0) {
    git -C $catalog checkout -q -B $Branch "origin/$Branch"; Check "checkout of $Branch"
} else {
    # no catalog branch yet: start it empty (orphan, nothing from the source branches)
    git -C $catalog checkout -q --orphan $Branch; Check "orphan branch $Branch"
    git -C $catalog rm -rq --cached --ignore-unmatch . *> $null
    Get-ChildItem $catalog -Force | Where-Object Name -ne '.git' | Remove-Item -Recurse -Force
    Set-Content -Path (Join-Path $catalog 'README.md') -Value '# Kinovna plugins' -Encoding utf8NoBOM
    git -C $catalog add README.md
    git -C $catalog commit -q -m 'Kinovna plugin catalog'; Check 'initial commit of the catalog'
    git -C $catalog push -q -u origin $Branch; Check 'push of the catalog'
}
$index = Join-Path $catalog 'index.json'
$released = if (Test-Path $index) { Get-Content $index -Raw | ConvertFrom-Json } else { $null }

# what will be released
$todo = @()
foreach ($id in $Plugins) {
    $manifest = Get-Content (Join-Path $root "plugins\$id\kinovna-plugin.json") -Raw | ConvertFrom-Json
    $tag = "$id-v$($manifest.version)"
    if ($Private) {
        $exists = [bool]($released.plugins | Where-Object id -eq $id |
            ForEach-Object { $_.versions } | Where-Object version -eq $manifest.version)
    } else {
        gh release view $tag -R $Repo *> $null
        $exists = $LASTEXITCODE -eq 0
    }
    if ($exists -and -not $Force) {
        Write-Host "   $tag already released, skipping" -ForegroundColor DarkGray
        continue
    }
    $todo += [pscustomobject]@{ Id = $id; Manifest = $manifest; Tag = $tag; Exists = $exists }
}
if ($todo.Count -eq 0) { Write-Host "`nNothing new to release." -ForegroundColor Cyan; exit 0 }

Step "Plugin web UI"
foreach ($t in $todo) {
    $ui = Join-Path $root "plugins\$($t.Id)\ui-src"
    if (Test-Path $ui) { pnpm -C $ui -s build; Check "build of UI $($t.Id) failed" }
}

Push-Location $root
try {
    $packages = $todo | ForEach-Object { '-p'; "kinovna-plugin-$($_.Id)" }
    Step 'Building for Windows'
    cargo build --release -q @packages; Check 'cargo build failed'
    Step 'Building for Linux (glibc 2.34)'
    cargo zigbuild --release -q --target "$linuxTarget.2.34" @packages; Check 'cargo zigbuild failed'
} finally { Pop-Location }

foreach ($t in $todo) {
    $id = $t.Id
    $dir = Join-Path $out $id
    Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $dir | Out-Null
    Step "Packaging $($t.Tag)"
    $manifestPath = Join-Path $root "plugins\$id\kinovna-plugin.json"
    & $cli pack $manifestPath (Join-Path $root "target\release\kinovna-plugin-$id.exe") $dir | Out-Null
    Check "plugin-pack windows $id"
    & $cli pack --target linux/x86_64 $manifestPath (Join-Path $root "target\$linuxTarget\release\kinovna-plugin-$id") $dir | Out-Null
    Check "plugin-pack linux $id"
    $zips = Get-ChildItem $dir -Filter '*.zip' | ForEach-Object { $_.FullName }

    if ($Private) {
        # packages next to the index: <id>/<version>/<file>, URL relative to index.json
        $rel = "$id/$($t.Manifest.version)"
        $target = Join-Path $catalog $rel
        New-Item -ItemType Directory -Force $target | Out-Null
        Copy-Item $zips $target -Force
        git -C $catalog add -- $rel; Check "adding packages $($t.Tag)"
    } else {
        $title = "$($t.Manifest.name) $($t.Manifest.version)"
        $body = if ($Notes) { $Notes } else { $t.Manifest.description }
        if ($t.Exists) {
            gh release upload $t.Tag @zips --clobber -R $Repo; Check "upload of packages $($t.Tag)"
        } else {
            gh release create $t.Tag @zips --title $title --notes $body -R $Repo; Check "release $($t.Tag)"
        }
    }
    foreach ($zip in $zips) {
        $name = Split-Path $zip -Leaf
        $url = if ($Private) { "$id/$($t.Manifest.version)/$name" }
            else { "https://github.com/$Repo/releases/download/$($t.Tag)/$name" }
        $catalogArgs = @('catalog', $index, $zip, $url)
        if ($Notes) { $catalogArgs += @('--notes', $Notes) }
        & $cli @catalogArgs; Check "writing to the catalog $name"
    }
}

if ($Private) {
    # only the newest version of each plugin stays (packages live in git, not in Releases)
    $data = Get-Content $index -Raw | ConvertFrom-Json
    foreach ($p in $data.plugins) {
        $p.versions = @($p.versions | Select-Object -First 1)
        $keep = $p.versions[0].version
        Get-ChildItem (Join-Path $catalog $p.id) -Directory -ErrorAction SilentlyContinue |
            Where-Object Name -ne $keep | Remove-Item -Recurse -Force
    }
    $data | ConvertTo-Json -Depth 20 | Set-Content -Path $index -Encoding utf8NoBOM
}

Step 'Catalog on GitHub'
& (Join-Path $PSScriptRoot 'catalog-readme.ps1') -Index $index -Out (Join-Path $catalog 'README.md') -Repo $Repo -Branch $Branch -Private:$Private
git -C $catalog add -A; Check 'staging of the catalog'
$message = "Release: $(($todo | ForEach-Object { $_.Tag }) -join ', ')"
if ($Private) {
    # a single commit, so old packages do not pile up in the history of the private repo
    $tree = git -C $catalog write-tree; Check 'write-tree of the catalog'
    $commit = git -C $catalog commit-tree $tree -m $message; Check 'commit of the catalog'
    git -C $catalog reset -q --soft $commit
    git -C $catalog push -q -f -u origin $Branch; Check 'push of the catalog'
} else {
    git -C $catalog commit -q -m $message; Check 'commit of the catalog'
    git -C $catalog push -q -u origin $Branch; Check 'push of the catalog'
}
Write-Host "`nDone: https://github.com/$Repo/tree/$Branch (catalog: https://raw.githubusercontent.com/$Repo/$Branch/index.json)" -ForegroundColor Cyan
