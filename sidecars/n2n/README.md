# Bundled N2N (GPL-3.0)

Binaries: `edge.exe`, `supernode.exe` (N2N v2.3, Windows x86_64 build).

## Source

The binaries identify themselves as:

```
Copyright 2007-16 - http://www.ntop.org
Copyright 2017-24 - https://github.com/mxre/n2n
Copyright 2025-26 - https://github.com/lucktu/n2n6
```

The Windows build source is **`lucktu/n2n6`** (a fork of `mxre/n2n`, itself based on
`ntop/n2n`). The upstream revision recorded when this build was reviewed:

```
https://github.com/lucktu/n2n6/commit/749763da5905fc2b4325ce10558583e7001fc0da
https://github.com/lucktu/n2n6/archive/749763da5905fc2b4325ce10558583e7001fc0da.tar.gz
```

Build (from the upstream README, using the MSVC generator on Windows):

```powershell
git clone https://github.com/lucktu/n2n6
cd n2n6
git checkout 749763da5905fc2b4325ce10558583e7001fc0da
mkdir build; cd build
cmake -G "Visual Studio 17 2022" -A x64 -DCMAKE_BUILD_TYPE=Release ..
cmake --build . --config Release
```

`win32/application.manifest` requests `requireAdministrator`, so `edge.exe` cannot be started
from a non-elevated process (`ERROR_ELEVATION_REQUIRED` 740). It also needs a TAP/WinTun
adapter installed.

## GPL compliance

N2N is licensed under GPL-3.0; see `LICENSE-GPL-3.0.txt`. Distributing the binary requires
the corresponding source. Before publishing a release, attach the matching source archive
(or a written offer) alongside `MeshDesk-*-full.zip`. If the binary was built from a
different commit than the one above, replace the hash with the actual build commit.
