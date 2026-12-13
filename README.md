# HomeHub

A small, self-hosted dashboard for the services on your home network. HomeHub is written in Rust and ships as a Docker container.

## Features in 0.1

- Public dashboard with no HomeHub account required
- First-run setup for an admin password, stored as an Argon2 hash
- Admin panel at `/admin`, with an optional 30-day login cookie
- Add, edit, remove, drag to reorder, and hide apps from public view
- App icon and dashboard background uploads (up to 5 MB each)
- Local address with an optional reverse-proxy URL
- Persistent configuration in `/data/homehub.json`

## Run with Docker Compose

1. Copy this repository to your server or NAS.
2. In `compose.yaml`, replace `ghcr.io/YOUR_GITHUB_USERNAME/homehub:0.1.0` with your published image, or remove the `image:` line to build locally.
3. Run `docker compose up -d --build`.
4. Open `http://SERVER-IP:8080`. Open `http://SERVER-IP:8080/admin` to set the initial admin password.

The `./data` directory stores HomeHub's configuration. Back it up to preserve your app list and settings. The container runs as an unprivileged user. To use a reverse proxy, forward HTTP traffic to port 8080 and configure TLS at the proxy.

On NAS systems with a Compose UI, use this repository's `compose.yaml`; adjust the host path for the data volume and the published port to fit your setup.

## App addresses

Enter a full local address such as `http://192.168.1.20:32400`. If a reverse-proxy URL is set, HomeHub opens that URL; the local address remains stored as the alternate address shown in the admin editor. Browser navigation cannot reliably detect that an external proxy is offline, so automatic failover is not available in 0.1.

## Development

```sh
cargo run
```

By default HomeHub binds to `0.0.0.0:8080` and stores its configuration at `/data/homehub.json`. Set `HOMEHUB_DATA=./data/homehub.json` when running outside Docker.

## Security notes

Use a unique admin password and put HomeHub behind HTTPS when accessing it outside a trusted local network. App links are opened in a new tab; HomeHub does not proxy traffic to those services. The public dashboard intentionally reveals only apps marked "Für alle sichtbar".

## License

MIT. See [LICENSE](LICENSE).
