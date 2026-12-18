# HomeHub

A small, self-hosted dashboard for the services on your home network. HomeHub is written in Rust and ships as a Docker container.

## Features in 0.6

- Public dashboard with no HomeHub account required
- First-run setup for an admin password, stored as an Argon2 hash
- Admin panel at `/admin`, with an optional 30-day login cookie
- Add, edit, remove, drag to reorder, and hide apps from public view
- App icon and dashboard background uploads (up to 5 MB each)
- Required local IP address with an optional preferred reverse-proxy URL; HomeHub falls back to the local address when the proxy URL is unreachable or returns a 5xx response
- Optional dashboard title, configurable during first-run setup and in settings
- Optional primary and fallback DNS servers for reverse-proxy URL checks
- Reverse-proxy reachability check with automatic fallback to the local address
- App icons are resized to a 256-pixel maximum edge and delivered as WebP
- Icons use the browser's private HTTP cache with revisioned URLs
- Liquid glass inspired admin controls with drag-and-drop icon uploads and full wallpaper previews
- Centered utility icons from the Uicons by Flaticon Figma community pack
- Persistent configuration in `/data/homehub.json`

## Run on a NAS with Docker Compose

The ready-to-use [compose.yaml](compose.yaml) targets UGREEN UGOS Pro and can also be adapted for Synology, TrueNAS, and other Docker hosts.

1. Create `/volume1/docker/homehub/data` on the NAS. In UGOS, use **Files → Copy storage path** to confirm the actual host path for your shared folder. Set that path as `source:` in `compose.yaml`.
2. Make sure the data directory is writable by the UID and GID from the `user:` line. The sample uses `1000:10`; adjust it to the account that owns or can write to the directory. HomeHub only needs write access to `/data`.
3. When the image is available, add the Compose project in **Docker → Project** in UGOS and start it.
4. Open `http://NAS-IP:8080`, then open `http://NAS-IP:8080/admin` to set the initial admin password.

The `create_host_path: false` setting makes Compose fail clearly if the host directory is missing instead of silently creating it with unexpected ownership. Change the left side of the port mapping if port 8080 is already in use.

For reverse-proxy access to HomeHub, route the proxy to port 8080 and configure TLS at the proxy. For each app, the local IP address is required and acts as a fallback. If an optional proxy URL responds from the HomeHub container, HomeHub redirects the browser there; if it is unreachable or responds with a 5xx status, HomeHub redirects to the local address. HomeHub does not proxy app traffic. Ensure the container's DNS and network can reach the proxy hostname (for example, through Pi-hole).

## Publish an image to GitHub Container Registry

The workflow at `.github/workflows/publish-image.yml` builds Linux `amd64` and `arm64` images and publishes them to `ghcr.io/esg-200/homehub` whenever a version tag such as `v0.6.0` is pushed. It uses GitHub Actions' automatically provided token; no registry password needs to be added as a secret.

To publish a release:

1. Push the workflow and source to GitHub.
2. Create and push a version tag such as `v0.6.0` (or publish a GitHub Release using that tag).
3. Wait for the **Publish container image** workflow to finish in the repository's Actions tab.
4. If the package should be installable without a GitHub login, open **Packages → homehub → Package settings** and change the container package visibility to **Public**. A public GHCR container image can be pulled anonymously. Package visibility is a separate setting from repository visibility, and GitHub does not let a public package be changed back to private.

While the package is private, NAS users need to authenticate to `ghcr.io` with permission to read it before starting Compose. Keep both the repository and package private until you are ready to grant public access.

The Compose file points to `0.6.0`. This is a prerelease; publish the matching GitHub Release as a prerelease before sharing it. The workflow publishes versioned tags, plus `latest`.

## App addresses

Enter a full local address such as `http://192.168.1.20:32400`; this is the required fallback. If a reverse-proxy URL is set, HomeHub checks it for up to ten seconds before redirecting the browser. A reachable proxy URL is preferred; connection, DNS, TLS, timeout, and server errors use the local address instead. The check runs inside the HomeHub container, so its DNS/network must be able to resolve and reach the reverse-proxy hostname.

In Settings, enter the IP of your primary DNS server (for example Pi-hole) and optionally a second DNS server. HomeHub tries the second server if the first lookup fails. Leave both empty to use the container system DNS. The container must be able to reach the configured servers on port 53.

## Images and browser storage

App images are stored with HomeHub's configuration in `/data/homehub.json`, then resized and cached in the browser as optimized WebP images. Cookies are not suitable for images: browsers limit their size and send cookies with every matching request. HomeHub uses normal browser HTTP caching with a revision in each image URL, so replacing an icon invalidates the previous cached copy.

## Development

```sh
HOMEHUB_DATA=./data/homehub.json cargo run
```

HomeHub binds to `0.0.0.0:8080` by default. The `data` directory stores HomeHub's app list, password hash, and uploaded images; back it up to preserve your setup.

## Security notes

Use a unique admin password and put HomeHub behind HTTPS when accessing it outside a trusted local network. App links are opened in a new tab; HomeHub does not proxy traffic to those services. The public dashboard intentionally reveals only apps marked "Für alle sichtbar".

## License

MIT. See [LICENSE](LICENSE).

## Icon attribution

The utility icons are from [Uicons by Flaticon](https://www.flaticon.com/uicons), sourced from the [Uicons Figma community file](https://www.figma.com/design/dRR7JSI7KCZTJ7qBnPLXRP/Uicons-by-Flaticon-%7C-Free-interface-icons--Community-). The Figma file describes them as free interface icons; consult Flaticon's current license and attribution terms when redistributing this project.

