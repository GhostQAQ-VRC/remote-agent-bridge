# EasyTier sidecar

Bundled unmodified EasyTier v2.6.4 Windows x86_64 binaries:

- `easytier-core.exe`
- `easytier-cli.exe`
- `wintun.dll`, `WinDivert64.sys`, `Packet.dll`

License: LGPL-3.0 (see `LICENSE-LGPL-3.0.txt`). Source:
https://github.com/EasyTier/EasyTier/tree/v2.6.4

MeshDesk starts `easytier-core.exe -c <generated easytier.toml>` when EasyTier is enabled,
and stops it on disable/exit. The binary remains a separate process; MeshDesk does not link it.
