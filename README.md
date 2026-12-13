# Brok-Snipe

eBay auction sniping service with web UI and MCP interface, written in Rust.

Replaces [ebay-snipe-server](https://github.com/ruippeixotog/ebay-snipe-server) (Scala/Akka) and [ebay-snipe-frontend](https://github.com/wicadmin/ebay-snipe-frontend) (Angular) with a single binary.

## Features

- **REST API** — schedule, list, and cancel auction snipes
- **MCP server** — Model Context Protocol interface on `/mcp` for AI assistant integration
- **Web UI** — htmx-based dashboard with orange theme
- **eBay scraping** — cookie-session login, auction info extraction, automated bidding
- **Smart scheduling** — gaussian-randomised snipe timing around auction end
- **JSON persistence** — snipes survive restarts via `/appdata/snipes.json`

## Quick Start

```bash
# Build
cargo build --release

# Run (without eBay credentials — UI/API work, bidding disabled)
BROK_SNIPER_PORT=3647 ./target/release/brok-snipe

# Run with eBay credentials
EBAY_USERNAME=*** EBAY_PASSWORD=yourpass ./target/release/brok-snipe
```

Open `http://localhost:3647` in your browser.

## Configuration

| Env Var | Default | Description |
|---------|---------|-------------|
| `BROK_SNIPER_PORT` | `3647` | HTTP listen port |
| `BROK_SNIPER_DATA_DIR` | `/appdata` | Directory for snipes.json persistence |
| `EBAY_USERNAME` | *(empty)* | eBay login username |
| `EBAY_PASSWORD` | *(empty)* | eBay login password |

## REST API

| Method | Path | Description |
|--------|------|-------------|
| GET | `/snipes` | List all scheduled snipes |
| GET | `/auction/{id}` | Fetch auction info from eBay |
| GET | `/auction/{id}/snipe` | Get snipe for an auction |
| POST | `/auction/{id}/snipe` | Schedule a snipe (body: `{bid, description?, quantity?}`) |
| DELETE | `/auction/{id}/snipe` | Cancel a scheduled snipe |

## MCP Tools

Connect any MCP client to `http://localhost:3647/mcp` (streamable HTTP transport).

| Tool | Description |
|------|-------------|
| `list_snipes` | List all currently scheduled snipes |
| `get_auction_info` | Get auction details from eBay |
| `schedule_snipe` | Schedule a bid on an auction |
| `cancel_snipe` | Cancel a scheduled snipe |

## Docker

```bash
docker build -f docker/Dockerfile -t brok-snipe:latest .
docker run -d -p 3647:3647 \
  -e EBAY_USERNAME=*** \
  -e EBAY_PASSWORD=yourpass \
  -v /path/to/appdata:/appdata \
  brok-snipe:latest
```

## Unraid Deployment

1. Copy `docker/unraid-template.xml` to `/boot/config/plugins/dockerMan/templates-user/my-brok-snipe.xml`
2. Place icon at `/mnt/user/appdata/icons/brok-snipe-icon.svg`
3. Create container via Unraid Docker tab or `docker create` with Unraid labels
4. Set `EBAY_USERNAME` and `EBAY_PASSWORD` in the template

## Architecture

```
brok-snipe (single binary)
├── axum HTTP server (:3647)
│   ├── REST API routes
│   ├── MCP endpoint (/mcp, streamable HTTP)
│   ├── Static files (/static/*)
│   └── Web UI (/)
├── eBay client (HTML scraping via scraper crate)
├── Snipe manager (scheduling + JSON persistence)
└── Scheduler (gaussian timing around auction end)
```

## Testing

```bash
cargo test          # 7 unit tests
cargo check         # type checking
cargo clippy        # linting
```

## License

MIT — see [LICENSE](LICENSE).

Based on work by [ruippeixotog](https://github.com/ruippeixotog) (ebay-snipe-server) and [wicadmin](https://github.com/wicadmin) (ebay-snipe-frontend).