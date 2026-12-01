# shtoy

Run [Shadertoy](https://www.shadertoy.com/) shaders fullscreen in
[esshader](https://github.com/shoebot/esshader), without a browser around them.

`esshader` already is Shadertoy-compatible: it prepends `iResolution`, `iTime`,
`iMouse`, `iDate` and `iChannel0-3` and calls `mainImage()` from its own `main()`.
`shtoy` is the part in front of it — resolve a source, prepare the few things the
viewer cannot supply, and start it.

```console
$ shtoy FILE                 run a local Shadertoy-style fragment shader
$ shtoy URL|ID               run a cached copy of https://www.shadertoy.com/view/<ID>
$ shtoy --import URL|ID      cache the source from the clipboard (copy it on the
                             site) and run it
$ shtoy --mirror URL|ID      cache a community mirror copy of the source
                             (Sourcegraph search + raw.githubusercontent.com)
$ shtoy -                    read the shader source from stdin
```

Options:

| option                      | meaning                                                          |
| --------------------------- | ---------------------------------------------------------------- |
| `--channel N FILE`          | bind `FILE` as `iChannelN` (repeatable, N = 0..3)                |
| `--keyboard N`              | bind the live keyboard atlas as `iChannelN`                      |
| `--legacy`                  | force GLES2/GLSL 100 instead of the default GLES3                |
| `--save`                    | cache the source, print its path, do not open the viewer         |
| `--list`                    | list cached shaders                                              |
| `-h`, `--help`              | the full help text                                               |

## Resolution order

1. `-` reads stdin into a temporary file (`--save` rejects it);
2. an existing file is run directly (`--import`/`--mirror`/`--save` reject it);
3. otherwise the argument must parse as a Shadertoy id;
4. an existing `$XDG_CACHE_HOME/shtoy/<id>.frag` always wins, even for `--import`;
5. `--import` caches the clipboard, `--mirror` caches a Sourcegraph match;
6. a shipped `$XDG_CONFIG_HOME/shtoy/shaders/<id>.frag` is used next;
7. with an API key, the Shadertoy API result is cached;
8. otherwise the id is reported as not cached.

Cached sources live at `$XDG_CACHE_HOME/shtoy/<id>.frag`, exactly as copied from
the site. `--list` prints cached ids first, then shipped ids the cache does not
shadow, marking the latter `(shipped)`.

## Preparation

Nothing is rewritten except what `esshader` cannot supply: `#version` and
shebang lines are dropped, and `iFrame`, `iTimeDelta` and `iFrameRate` become
defines when the source uses them without declaring them. GLES3 (GLSL 300 es) is
the default; `--legacy` switches to GLES2/GLSL 100, and a source that calls
`texture2D()` without `texture()` requests it automatically.

Only the Image pass runs: multi-pass shaders (Buffer A-D) are not supported.
`iChannelResolution`, `iChannelTime` and `iDate` are declared but never filled by
`esshader`, and `iMouse` carries press flags in `.zw` instead of Shadertoy's
click position. Quit with `ESC` or `q`. `esshader` loads channels through SOIL,
which rejects progressive JPEGs — convert those to baseline or PNG first.

## Environment

| variable                | meaning                                                            |
| ----------------------- | ------------------------------------------------------------------ |
| `SHTOY_PROXY`           | SOCKS5 proxy for the network modes (default `socks5h://127.0.0.1:10808`; empty = direct) |
| `SHADERTOY_API_KEY`     | Shadertoy app key; `$XDG_CONFIG_HOME/shtoy/api_key` is the fallback |

Cloudflare fronts shadertoy.com, so keyed calls from a challenged host are
rejected as well — `--import` is the reliable way to get a shader in. `--mirror`
never touches shadertoy.com: it searches Sourcegraph for files citing the view
URL, downloads candidates through the same proxy and caches the first one with a
`mainImage()` entry point. Mirrors are third-party copies and only single-pass
sources are fetched.

## Install

```console
$ nix run github:neg-serg/rust-pkgs#shtoy -- --list
$ nix profile install github:neg-serg/rust-pkgs#shtoy
```

As a flake input, following the host's nixpkgs:

```nix
inputs.rust-pkgs.url = "github:neg-serg/rust-pkgs";
inputs.rust-pkgs.inputs.nixpkgs.follows = "nixpkgs";

# in an overlay
shtoy = final.callPackage (inputs.rust-pkgs + "/shtoy/package.nix") { };
```

The package wrapper prepends `esshader` to `PATH`, because the tool locates the
viewer with a plain `command -v` lookup.

## Checks

From the `rust-pkgs` repository root:

```console
$ nix flake check -L
```

The `shtoy-cli` check runs the binary against a stub `esshader` and asserts the
`--list` layout, the rewrite (`#version`/`#!` dropped, `iFrame` defined), the
automatic GLES2 switch, the unbound-channel note, stdin handling and the
`--save` rejections — no GPU, no network. CI also builds `.#all` and runs
per-crate `cargo fmt --check` and `cargo clippy`.

## License

MIT — see [LICENSE](LICENSE).
