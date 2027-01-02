$ErrorActionPreference = 'Stop'

$tools = Split-Path -Parent $MyInvocation.MyCommand.Definition
# The machine's value: that of an emulated process names the emulated processor.
if ([Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE', 'Machine') -eq 'ARM64') {
  $target = 'aarch64-pc-windows-msvc'
  $checksum = '@aarch64-pc-windows-msvc@'
} else {
  $target = 'x86_64-pc-windows-msvc'
  $checksum = '@x86_64-pc-windows-msvc@'
}

$archive = @{
  PackageName    = $env:ChocolateyPackageName
  Url64bit       = "https://github.com/kromych/badc/releases/download/v@VERSION@/badx-v@VERSION@-$target.zip"
  Checksum64     = $checksum
  ChecksumType64 = 'sha256'
  UnzipLocation  = $tools
}
Install-ChocolateyZipPackage @archive

# Chocolatey itself makes the command badx, from the name of the executable.
foreach ($name in '@LINKS@'.Split(' ')) {
  Install-BinFile -Name $name -Path (Join-Path $tools "badx-v@VERSION@-$target\badx.exe")
}
