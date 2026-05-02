# Warp Terminal (Community Fork)

This project is a modified version of the [Warp Terminal](https://github.com/warpdotdev/warp) open-source release.

## Differences from Upstream

- **Custom API Endpoint**: Supports configuring a custom API endpoint compatible with the Anthropic Message format by placing a `settings.json` file in the same directory as the executable. No source code changes are needed to connect to a custom AI backend.

## settings.json Configuration

Create a `settings.json` file next to the executable:

```json
{
  "api": {
    "base_url": "https://your-custom-api.example.com/v1/messages",
    "api_key": "your-api-key",
    "model": "your-model-name"
  }
}
```

| Field | Description |
|-------|-------------|
| `base_url` | Custom API endpoint URL, must be compatible with the Anthropic Message format |
| `api_key` | API key for authentication |
| `model` | Model name to use |

## Build & Run

```bash
./script/bootstrap   # platform-specific setup
./script/run         # build and run Warp
./script/presubmit   # format, clippy, and tests
```

## Upstream Project

- Website: [https://www.warp.dev](https://www.warp.dev)
- Repository: [https://github.com/warpdotdev/warp](https://github.com/warpdotdev/warp)
- Docs: [https://docs.warp.dev](https://docs.warp.dev)

## Licensing

This project inherits the upstream licensing:
- UI framework (`warpui_core` and `warpui` crates): [MIT license](LICENSE-MIT)
- All other code: [AGPL v3](LICENSE-AGPL)
