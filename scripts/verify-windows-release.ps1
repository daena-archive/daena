# Run on a disposable Windows runner. A silent NSIS install also writes to the registry.
param(
    [Parameter(Mandatory)] [string] $Archive,
    [Parameter(Mandatory)] [ValidateSet('x86_64', 'aarch64')] [string] $Architecture
)

$ErrorActionPreference = 'Stop'
$work = [System.IO.Directory]::CreateTempSubdirectory('daena-').FullName
Expand-Archive -LiteralPath $Archive -DestinationPath $work
$installers = @(Get-ChildItem -LiteralPath $work -File -Filter '*.exe')
if ($installers.Count -ne 1 -or $installers[0].Length -eq 0) {
    throw "Expected one non-empty NSIS installer in $Archive."
}

# Tauri patches the bundle type for NSIS, then restores target/release/daena.exe.
# Compare against the executable shipped inside the installer.
$payload = Join-Path $work 'payload'
& 7z e $installers[0].FullName "-o$payload" 'daena.exe' -y
if ($LASTEXITCODE -ne 0) {
    throw "Failed to extract daena.exe from the NSIS installer (7-Zip exit code $LASTEXITCODE)."
}
$expectedHash = (Get-FileHash -LiteralPath (Join-Path $payload 'daena.exe')).Hash

# NSIS requires /D to be the final argument, unquoted even when the path contains spaces.
$destination = Join-Path $work 'installed'
$process = Start-Process -FilePath $installers[0].FullName -ArgumentList "/S /D=$destination" -Wait -PassThru
if ($process.ExitCode -ne 0) {
    throw "NSIS installation failed with exit code $($process.ExitCode)."
}

$app = Join-Path $destination 'daena.exe'
if ((Get-FileHash -LiteralPath $app).Hash -ne $expectedHash) {
    throw 'Installed daena.exe differs from the NSIS payload.'
}

# The NSIS launcher can be x86 even when it installs a native ARM64 application.
$expected = @{ x86_64 = 'Amd64'; aarch64 = 'Arm64' }[$Architecture]
$reader = [System.Reflection.PortableExecutable.PEReader]::new([System.IO.File]::OpenRead($app))
try {
    $machine = $reader.PEHeaders.CoffHeader.Machine.ToString()
    if ($machine -ne $expected -or -not $reader.PEHeaders.IsExe) {
        throw "Expected an executable for $expected in $Archive, found $machine."
    }
    Write-Host "Verified installed daena.exe ($machine) from $Archive."
} finally {
    $reader.Dispose()
}
