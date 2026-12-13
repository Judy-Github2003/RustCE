# Build and test RustCE with a native x64 Windows toolchain.
[CmdletBinding()]
param([switch]$SkipTests)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    function Invoke-RustCeCargo {
        & cargo.exe @args
        if ($LASTEXITCODE -ne 0) { throw "Cargo failed ($LASTEXITCODE)" }
    }
    function Copy-RustCeLoader([string]$Folder) {
        $hash='86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5'
        $loader=Get-ChildItem -LiteralPath "$Folder\build" -File -Filter WebView2Loader.dll -Recurse |
            Where-Object { $_.Directory.Name -eq 'x64' -and $_.FullName -match 'webview2-com-sys' -and
                (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash -eq $hash } |
            Select-Object -First 1
        if (!$loader) { throw 'Expected Microsoft WebView2 loader for x64 not found. Check the locked SDK version.' }
        Copy-Item -LiteralPath $loader.FullName -Destination "$Folder\WebView2Loader.dll"
    }
    if (!((rustc.exe -vV) -match '^host: x86_64-pc-windows-')) { throw 'Use a native x64 Windows Rust toolchain.' }
    $meta=Invoke-RustCeCargo metadata --format-version 1 --locked --no-deps | ConvertFrom-Json
    $folder=Join-Path $meta.target_directory 'release'
    if (!$SkipTests) {
        Invoke-RustCeCargo test --locked --release --features desktop-test
        Invoke-RustCeCargo build --locked --release --features desktop-test
        Copy-RustCeLoader $folder
        $check=Start-Process -FilePath "$folder\rustce-studio.exe" -ArgumentList '--smoke-test' -WindowStyle Hidden -PassThru
        if (!$check.WaitForExit(38000)) { throw 'WebView2 test timed out' }
        if ($check.ExitCode -ne 0) { throw "WebView2 test failed ($($check.ExitCode))" }
        Write-Host 'WebView2 check passed.'
    }
    # Rebuild without the test driver before distributing.
    Invoke-RustCeCargo build --locked --release --features desktop
    Copy-RustCeLoader $folder
    if (!$SkipTests) {
        foreach ($test in 'mcp','selection') {
            & node.exe "tests/$test.mjs" "$folder\rustce.exe"
            if ($LASTEXITCODE -ne 0) { throw "Protocol test failed ($test)" }
        }
    }
    Write-Host "Release output in $folder"
} finally {
    Pop-Location
}
