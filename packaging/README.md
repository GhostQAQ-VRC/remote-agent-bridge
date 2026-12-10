# Packaging notes

- Windows installer: `cd apps/desktop && npm run tauri build` produces an NSIS installer under
  `src-tauri/target/release/bundle/nsis/`. `--no-bundle` builds only the executable.
- Code signing: configure a certificate in `tauri.conf.json` (`bundle.windows.certificateThumbprint`
  / `signCommand`) and sign both the app and any future sidecar binaries.
- The optional server builds with `cargo build --release -p md-server`, then can be shipped in a
  slim container (`md-server <bind-address>`); TLS termination is expected in front of it until
  the built-in rustls listener lands.
- Sidecars (EasyTier, N2N, FRP) are bundled under `sidecars/` and shipped in the
  `*-full.zip` portable archive; the single-file build expects a sibling `sidecars/` folder.
  See `sidecars/README.md` for license, build and lifecycle notes. The N2N GPL-3.0 source
  archive must be attached to releases (see `sidecars/n2n/README.md`).
