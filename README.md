# HomeHub

A small, self-hosted dashboard for the services on your home network. HomeHub is written in Rust and ships as a Docker container.
** Disclaimer: YES, this is a project written by AI, but it closely follows my (a real person's) exact wishes and specifications. **
## Features in 1.0

- Public dashboard with no HomeHub account required
- First-run setup for an admin password, stored as an Argon2 hash
- Admin panel at `/admin`, with an optional 30-day login cookie
- Add, edit, remove, drag to reorder, and hide apps from public view
- App icon uploads up to 5 MB and dashboard background uploads without a fixed image size limit
- One IP address or URL per link
- Optional dashboard title, configurable during first-run setup and in settings
- Optional primary and secondary DNS servers for resolving link hostnames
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

For reverse-proxy access to HomeHub, route the proxy to port 8080 and configure TLS at the proxy. Enter each app address or its reverse-proxy URL as the link destination.

## Publish an image to GitHub Container Registry

The workflow at `.github/workflows/publish-image.yml` builds Linux `amd64` and `arm64` images and publishes them to `ghcr.io/esg-200/homehub` whenever a version tag such as `v1.0.0` is pushed. It uses GitHub Actions' automatically provided token; no registry password needs to be added as a secret.

To publish a release:

1. Push the workflow and source to GitHub.
2. Create and push a version tag such as `v1.0.0` (or publish a GitHub Release using that tag).
3. Wait for the **Publish container image** workflow to finish in the repository's Actions tab.
4. If the package should be installable without a GitHub login, open **Packages → homehub → Package settings** and change the container package visibility to **Public**. A public GHCR container image can be pulled anonymously. Package visibility is a separate setting from repository visibility, and GitHub does not let a public package be changed back to private.

While the package is private, NAS users need to authenticate to `ghcr.io` with permission to read it before starting Compose. Keep both the repository and package private until you are ready to grant public access.

The Compose file points to `1.0.0`. Publish the matching GitHub Release when ready. The workflow publishes versioned tags, plus `latest`.

## App addresses

Enter one IP address or URL per link. Existing links with a reverse-proxy URL continue to use that URL. In Settings, you can optionally enter a primary and secondary DNS server. HomeHub uses them to resolve link hostnames before redirecting. The secondary server is tried if the first lookup fails. Your browser must also be able to resolve the hostname.

## Images and browser storage

App icons are stored with HomeHub's configuration in `/data/homehub.json`, then resized and cached in the browser as optimized WebP images. Background images are stored alongside the configuration in `/data`. Cookies are not suitable for images: browsers limit their size and send cookies with every matching request. HomeHub uses normal browser HTTP caching with a revision in each image URL, so replacing an icon invalidates the previous cached copy.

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
