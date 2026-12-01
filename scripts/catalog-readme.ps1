# README of the plugin catalog from index.json (called by publish-plugins.ps1).
# -Private = README of a private catalog (a private repo, branch `catalog`).
param(
    [Parameter(Mandatory)][string]$Index,
    [Parameter(Mandatory)][string]$Out,
    [string]$Repo = 'Kinovna/kinovna-plugins',
    [string]$Branch = 'main',
    [switch]$Private
)

$ErrorActionPreference = 'Stop'
$catalog = Get-Content $Index -Raw | ConvertFrom-Json
$raw = "raw.githubusercontent.com/$Repo/$Branch/index.json"

$official = $Repo -eq 'Kinovna/kinovna-plugins'
$plugins = $catalog.plugins
$rows = foreach ($p in $plugins) {
    $latest = $p.versions | Select-Object -First 1
    $platforms = ($latest.platforms | ForEach-Object { "$($_.os)/$($_.arch)" }) -join ', '
    $name = if ($p.homepage) { "[$($p.name)]($($p.homepage))" } else { $p.name }
    "| $name | ``$($p.id)`` | $($latest.version) | $platforms | $($p.description) |"
}

$use = if ($Private) {
    @"
Private plugin catalog. The repository is private, so the catalog URL carries a GitHub token with
read access to it (fine-grained token, repository ``$Repo``, permission **Contents: Read-only**).
The packages are stored next to [``index.json``](index.json) and are downloaded with the same token.

## Use it in Kinovna

Add it next to the official catalog in **Settings → Plugins → Plugin catalogs**:

``````json
{
  "Kinovna": "https://raw.githubusercontent.com/Kinovna/kinovna-plugins/main/index.json",
  "Kinovna private": "https://x:<token>@$raw"
}
``````

The token is only visible to administrators and is never shown in error messages or logs.
"@
} elseif (-not $official) {
    @"
Additional plugins for [Kinovna](https://github.com/Kinovna/kinovna), distributed as built
packages only. Packages are attached to [releases](https://github.com/$Repo/releases), the catalog
is [``index.json``](index.json).

## Use it in Kinovna

Add it next to the official catalog in **Settings → Plugins → Plugin catalogs**:

``````json
{
  "Kinovna": "https://raw.githubusercontent.com/Kinovna/kinovna-plugins/main/index.json",
  "Kinovna extra": "https://$raw"
}
``````
"@
} else {
    @"
Official plugin catalog for [Kinovna](https://github.com/Kinovna/kinovna). Packages are attached
to [releases](https://github.com/$Repo/releases), the catalog is [``index.json``](index.json).

## Use it in Kinovna

The catalog is preset on new servers. To add it, go to **Settings → Plugins → Plugin catalogs**:

``````json
{ "Kinovna": "https://$raw" }
``````
"@
}

$text = @"
# Kinovna plugins$(if ($Private) { ' (private)' } elseif (-not $official) { ' (extra)' })

$use

Then install plugins in **Administration → Plugins → Catalog**. The scheduled task
**Update plugins** installs new versions automatically (can be switched off in Settings or per
plugin). A version that asks for new permissions is never installed automatically.

## Plugins

| Plugin | ID | Version | Platforms | Description |
|---|---|---|---|---|
$($rows -join "`n")
"@

Set-Content -Path $Out -Value $text -Encoding utf8NoBOM
