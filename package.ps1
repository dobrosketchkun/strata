# Build the two silent Windows previews from a locked workspace.
[CmdletBinding()]
param([switch]$Offline)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$previous = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
try {
    $triple = 'x86_64-pc-windows-msvc'
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
    $network = @()
    if ($Offline) { $network = @('--offline') }
    cargo build --locked --release --target $triple --features portable --bins @network
    if ($LASTEXITCODE -ne 0) { throw 'Building Strata failed' }
    $json = cargo metadata --format-version 1 --locked --filter-platform $triple @network
    if ($LASTEXITCODE -ne 0) { throw 'Reading dependency metadata failed' }
    $metadata = $json | ConvertFrom-Json
    $target = $metadata.target_directory
    $bin = Join-Path $target "$triple/release"
    # Use a fresh folder and an explicit file list. User saves never enter the archive.
    $staging = Join-Path $target ("bundle-" + [guid]::NewGuid().ToString('N'))
    $out = Join-Path $staging 'Strata'
    New-Item -ItemType Directory -Path "$out/asset-pack" -Force | Out-Null
    Copy-Item -LiteralPath "$bin/main.exe" -Destination "$out/Matter Lab.exe"
    Copy-Item -LiteralPath "$bin/expedition.exe" -Destination "$out/Expedition.exe"
    Copy-Item -LiteralPath "PORTABLE.txt" -Destination "$out/Read me.txt"
    Copy-Item -LiteralPath "amber.bat" -Destination "$out/amber.bat"
    Copy-Item -LiteralPath "world-editor.bat" -Destination "$out/world-editor.bat"
    Copy-Item -LiteralPath "entity-editor.bat" -Destination "$out/entity-editor.bat"
    Copy-Item -LiteralPath "material-editor.bat" -Destination "$out/material-editor.bat"
    Copy-Item -LiteralPath "ability-editor.bat" -Destination "$out/ability-editor.bat"
    Copy-Item -LiteralPath "studio.bat" -Destination "$out/studio.bat"
    Copy-Item -LiteralPath "STUDIO.md" -Destination "$out/STUDIO.md"
    Copy-Item -LiteralPath "ABILITIES.md" -Destination "$out/ABILITIES.md"
    Copy-Item -LiteralPath "MATERIALS.md" -Destination "$out/MATERIALS.md"
    Copy-Item -LiteralPath "ENTITIES.md" -Destination "$out/ENTITIES.md"
    Copy-Item -LiteralPath "SCRIPTING.md" -Destination "$out/SCRIPTING.md"
    Copy-Item -LiteralPath "engine/materials.json" -Destination "$out/asset-pack/materials.json"
    Copy-Item -LiteralPath "assets/creatures.json" -Destination "$out/asset-pack/creatures.json"
    Copy-Item -LiteralPath "assets/prefabs.json" -Destination "$out/asset-pack/prefabs.json"
    Copy-Item -LiteralPath "assets/behaviors.rhai" -Destination "$out/asset-pack/behaviors.rhai"
    Copy-Item -LiteralPath "assets/expedition.json" -Destination "$out/asset-pack/expedition.json"
    Copy-Item -LiteralPath "assets/expedition.rhai" -Destination "$out/asset-pack/expedition.rhai"
    Copy-Item -LiteralPath "assets/world.json" -Destination "$out/asset-pack/world.json"
    Copy-Item -LiteralPath "WORLDGEN.md" -Destination "$out/WORLDGEN.md"
    $registry = Get-Content -LiteralPath 'assets/registry.json' -Raw -Encoding UTF8 | ConvertFrom-Json
    foreach ($creature in $registry.creatures.PSObject.Properties) {
        $creature.Value.PSObject.Properties.Remove('attack')
    }
    $visuals = @{creatures=$registry.creatures} | ConvertTo-Json -Depth 24
    $utf8 = [Text.UTF8Encoding]::new($false)
    [IO.File]::WriteAllText("$out/asset-pack/registry.json",$visuals,$utf8)

    $notices = [Text.StringBuilder]::new()
    foreach ($pkg in $metadata.packages | Where-Object source | Sort-Object name,version) {
        [void]$notices.AppendLine("---- $($pkg.name) $($pkg.version)   $($pkg.license) ----")
        [void]$notices.AppendLine($pkg.repository)
        $crate = Split-Path -Parent $pkg.manifest_path
        $files = Get-ChildItem -LiteralPath $crate -File | Where-Object Name -Match '^(LICENSE|NOTICE|COPYING|UNLICENSE)'
        foreach ($file in $files) {
            [void]$notices.AppendLine([IO.File]::ReadAllText($file.FullName))
        }
        [void]$notices.AppendLine()
    }
    [IO.File]::WriteAllText("$out/Third party notices.txt",$notices.ToString(),$utf8)
    $zip = Join-Path $staging 'Strata-Windows-x64.zip'
    tar.exe -a -cf $zip -C $staging Strata
    if ($LASTEXITCODE -ne 0) { throw 'Archiving Strata failed' }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    Copy-Item -LiteralPath $zip -Destination dist -Force
    Get-Item -LiteralPath 'dist/Strata-Windows-x64.zip' | Select-Object FullName,Length
} finally {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $previous
    Pop-Location
}
