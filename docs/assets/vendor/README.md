# Vendored files

Files copied into the repository so that the built site makes no request to another host when
someone views it.

| File | What | Version | Source | SHA-256 |
|---|---|---|---|---|
| `mermaid.min.js` | Mermaid, the diagram library (`dist/mermaid.min.js` of the npm package `mermaid`) | 11.17.2 | `https://registry.npmjs.org/mermaid/-/mermaid-11.17.2.tgz` (npm integrity `sha512-V6K3C8EBdEsPFZXSKMJe6ppQOENxuHARr9GvHX4hh47lAbhMRD9qf4oEK7LoaRQxULMa80/qt5gHO73aCleBBg==`, checked against the registry) | `581ed7d74bd9048d0e3a91363927d72ef22942d7722546b27f7cc29e35390eb8` |
| `mermaid-LICENSE.txt` | Mermaid's licence (MIT), from the same package | 11.17.2 | same tarball, `package/LICENSE` | `ec9fb67dcb25eccc416ed56e1aab819222c805a2a4bfe4cb19e7556bf2ffde80` |

Mermaid 11 is the major version that Material for MkDocs loads from a CDN by default
(`mermaid@11`). The file sets the global `mermaid` and loads nothing else.

## How it is used

`mkdocs.yml` lists the file under `extra_javascript`. Material's script draws a diagram with the
global `mermaid` when one exists and fetches `https://unpkg.com/mermaid@11/dist/mermaid.min.js`
only when it does not.

## To update

Download the tarball of the new version from the npm registry, check its integrity against
`https://registry.npmjs.org/mermaid/<version>`, copy `package/dist/mermaid.min.js` and
`package/LICENSE`, and change this table.
