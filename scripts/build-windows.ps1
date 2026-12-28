# Builds dist\TinyDictation.exe. Needs Rust and Visual Studio Build Tools 2022 with C++.
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\tiny-dictation.exe 'dist\TinyDictation.exe'
Write-Host 'Done: dist\TinyDictation.exe'
