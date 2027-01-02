$ErrorActionPreference = 'Stop'

foreach ($name in '@LINKS@'.Split(' ')) {
  Uninstall-BinFile -Name $name
}
