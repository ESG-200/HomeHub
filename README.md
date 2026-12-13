# HomeHub

A small, self-hosted dashboard for the services on your home network. HomeHub is written in Rust and ships as a Docker container.

## Features in 0.2

- Public dashboard with no HomeHub account required
- First-run setup for an admin password, stored as an Argon2 hash
- Admin panel at `/admin`, with an optional 30-day login cookie
- Add, edit, remove, drag to reorder, and hide apps from public view
- App icon and dashboard background uploads (up to 5 MB each)
- Local address with an optional reverse-proxy URL
- Optional dashboard title, configurable during first-run setup and in settings
- Reverse-proxy reachability check with automatic fallback to the local address
- Persistent configuration in `/data/homehub.json`

## Run on a NAS with Docker Compose

The ready-to-use [compose.yaml](compose.yaml) targets UGREEN UGOS Pro and can also be adapted for Synology, TrueNAS, and other Docker hosts.

1. Create `/volume1/docker/homehub/data` on the NAS. In UGOS, use **Files → Copy storage path** to confirm the actual host path for your shared folder. Set that path as `source:` in `compose.yaml`.
2. Make sure the data directory is writable by the UID and GID from the `user:` line. The sample uses `1000:10`; adjust it to the account that owns or can write to the directory. HomeHub only needs write access to `/data`.
3. When the image is available, add the Compose project in **Docker → Project** in UGOS and start it.
4. Open `http://NAS-IP:8080`, then open `http://NAS-IP:8080/admin` to set the initial admin password.

The `create_host_path: false` setting makes Compose fail clearly if the host directory is missing instead of silently creating it with unexpected ownership. Change the left side of the port mapping if port 8080 is already in use.

For reverse-proxy access, route the proxy to port 8080 and configure TLS at the proxy. The optional proxy URL you enter for each app is opened directly by the browser; HomeHub does not proxy requests to those services.

## Publish an image to GitHub Container Registry

The workflow at `.github/workflows/publish-image.yml` builds Linux `amd64` and `arm64` images and publishes them to `ghcr.io/esg-200/homehub` whenever a version tag such as `v0.2.0` is pushed. It uses GitHub Actions' automatically provided token; no registry password needs to be added as a secret.

To publish a release:

1. Push the workflow and source to GitHub.
2. Create and push a version tag such as `v0.2.0` (or publish a GitHub Release using that tag).
3. Wait for the **Publish container image** workflow to finish in the repository's Actions tab.
4. If the package should be installable without a GitHub login, open **Packages → homehub → Package settings** and change the container package visibility to **Public**. A public GHCR container image can be pulled anonymously. Package visibility is a separate setting from repository visibility, and GitHub does not let a public package be changed back to private.

While the package is private, NAS users need to authenticate to `ghcr.io` with permission to read it before starting Compose. Keep both the repository and package private until you are ready to grant public access.

The Compose file points to `0.2.0`. This is a prerelease; publish the matching GitHub Release as a prerelease before sharing it. The workflow publishes versioned tags, plus `latest`.

## App addresses

Enter a full local address such as `http://192.168.1.20:32400`. If a reverse-proxy URL is set, HomeHub checks whether it responds before redirecting the browser. When the check fails or times out, HomeHub redirects to the local address. The check is made from the HomeHub container, so its DNS/network must be able to resolve and reach the reverse-proxy hostname.

## Development

```sh
HOMEHUB_DATA=./data/homehub.json cargo run
```

HomeHub binds to `0.0.0.0:8080` by default. The `data` directory stores HomeHub's app list, password hash, and uploaded images; back it up to preserve your setup.

## Security notes

Use a unique admin password and put HomeHub behind HTTPS when accessing it outside a trusted local network. App links are opened in a new tab; HomeHub does not proxy traffic to those services. The public dashboard intentionally reveals only apps marked "Für alle sichtbar".

## License

MIT. See [LICENSE](LICENSE).
