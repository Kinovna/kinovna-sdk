<p align="center"><img src="brand/png/wordmark.png" alt="Kinovna" width="360"></p>

# Kinovna SDK

Everything needed to write plugins for [Kinovna](https://github.com/Kinovna/kinovna-releases),
a home media server focused on direct play.

| Path | What |
|---|---|
| `rust/plugin-sdk` | `kinovna-plugin-sdk` – plugin runtime: separate process speaking JSON-RPC over stdio |
| `rust/plugin-package` | `kinovna-plugin-package` + CLI `kinovna-plugin pack \| catalog` – packages per platform and the catalog `index.json` |
| `rust/extensions` | `kinovna-extensions` – extension interfaces and types shared by the server and plugins |
| `js/plugin-ui` | `@kinovna/plugin-ui` – web UI of plugin pages (Svelte 5, bridge over `postMessage`) |
| `brand` | Logo, colours and images of Kinovna (`node scripts/make-brand.mjs`) |
| `docs` | Plugin system and extension points (Czech) |

## Use in a plugin

```toml
[dependencies]
kinovna-plugin-sdk = { git = "https://github.com/Kinovna/kinovna-sdk", branch = "master" }
kinovna-extensions = { git = "https://github.com/Kinovna/kinovna-sdk", branch = "master" }
```

```json
"@kinovna/plugin-ui": "github:Kinovna/kinovna-sdk#master&path:js/plugin-ui"
```

Official plugins: [Kinovna/kinovna-plugins](https://github.com/Kinovna/kinovna-plugins).

## Release a plugin

```sh
cargo install --git https://github.com/Kinovna/kinovna-sdk kinovna-plugin-package
kinovna-plugin pack plugins/my-plugin/kinovna-plugin.json target/release/kinovna-plugin-my-plugin dist
kinovna-plugin catalog index.json dist/kinovna-plugin-my-plugin_1.0.0_linux_x86_64.zip <url>
```

## License

MIT
