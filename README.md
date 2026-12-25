# nsh-android-panel

Transparent overlay panel Activity with cross-window blur for [Native Shell (NSH)](https://nsh.dev) Android apps, as an [nshm](https://nsh.dev/docs/nshm).

## Installation

Add `nsh-android-panel` to an NSH app:

```sh
nsh add github:DOHEX/nsh-android-panel
```

Or develop against a local checkout:

```sh
nsh add --path ../nsh-android-panel
```

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
