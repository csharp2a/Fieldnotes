# Local-first Markdown Notes

A polished, configurable note-taking system built around portable Markdown files and attachments. Architecture is defined as a baseline; feasibility spikes are underway before production implementation.

## Project principles

- Markdown files and original attachments are the durable source of truth.
- The user chooses the library folder. The app must not require a proprietary cloud service or paid subscription.
- Linux and Windows desktop use must work offline. A responsive web interface serves phone access over LAN/VPN.
- Search indexes and other derived data must be rebuildable from the library.
- Provide a documented API and MCP integration; MCP should use the same supported API as other clients.
- Prefer a polished, configurable interface with a useful landing page over a plugin-assembly experience.

See [the product brief](docs/product-brief.md), [architecture baseline](docs/architecture.md), and [spike results](spikes/README.md). Architecture choices remain subject to the recorded validation risks.