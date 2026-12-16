# Native build and package

Verified values for this revision (Horizon Nightly 2026-12-13, Minecraft Java 26.3):

| Item | Value |
| --- | --- |
| Pinned Horizon build | `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (Nightly `7ec3f5b`) |
| Native build selected by the launcher | `native-7ec3f5b-d979b5f1e8a3` |
| Mixin patch result | `Function replacement: 3 functions patched by 6 mixins, without rebuilding the game` |
| Package | `dist/shieldstatus.hmod` |
| Package size | `35892` bytes |
| Package SHA-256 | `ca5d429b2a300139a8e4c8558283713099d965862701e892d83f92cd7e6815b4` |

Commands used:

```sh
cargo test
cargo horizon-mod check
cargo horizon-mod build
horizon-launcher native-build . --instance "<Instance>" --trust-native-code
```

`cargo test`: 12 passed, 0 failed.
`cargo horizon-mod check`: accepted against `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (212 API items).
`horizon-launcher native-build`: `native-7ec3f5b-d979b5f1e8a3 built and selected for its instance.`

This file lives in `docs/`, outside the files packed into the `.hmod`, so it records the build
name and package hash without changing either.
