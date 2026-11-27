# accord

accord compiles Xcode asset catalogs (`.xcassets`) and Icon Composer icons (`.icon`) into
`Assets.car` on Linux. It takes the same arguments as Apple's macOS-only `actool`, so a build can
call `accord` in its place.

```sh
accord --compile out --platform iphoneos --minimum-deployment-target 17.0 \
    --app-icon AppIcon --target-device iphone --target-device ipad \
    --output-partial-info-plist out/partial.plist Assets.xcassets
```

```console
$ ls -1 out
AppIcon60x60@2x.png
AppIcon76x76@2x~ipad.png
Assets.car
partial.plist
```

`Assets.car` goes into the app bundle with the loose home-screen icons; `partial.plist` holds the
`CFBundleIcons` keys to merge into the app's `Info.plist`.

## Install

Each [release](https://github.com/MiloLug/dine-accord/releases) carries prebuilt x86_64 binaries,
`accord-x86_64-linux` and `accord-x86_64-windows.exe`; the Windows one is built but not tested.
From source, with Rust 1.89 or later:

```sh
cargo install --git https://github.com/MiloLug/dine-accord
```

`accord --version` prints a fixed `actool` version plist (26.3, build 24506), whatever
`--xcode-version` says.

## Usage

macOS app icon from an Icon Composer bundle (writes `Assets.car`, `AppIcon.icns`, `partial.plist`):

```sh
accord --compile out --platform macosx --minimum-deployment-target 11.0 \
    --app-icon AppIcon --output-partial-info-plist out/partial.plist AppIcon.icon
```

As with `actool`, the `.icns` and plist keys appear only when the bundle name equals `--app-icon`.

Several documents in one catalog:

```sh
accord --compile out --platform iphoneos --minimum-deployment-target 17.0 \
    --app-icon AppIcon --target-device iphone --output-partial-info-plist out/partial.plist \
    AppIcon.icon Assets.xcassets
```

`--accent-color AccentColor` adds `NSAccentColorName`; `--include-all-app-icons` also compiles the
other app icon sets as `CFBundleAlternateIcons`.

### Reading a compiled catalog

These work on any `.car`, including Apple's:

| Command | What it does |
|---|---|
| `accord inspect [--json] Assets.car` | prints the header, key format, facets and every rendition |
| `accord diff apple.car ours.car` | one line per structural difference; exits 1 if any |
| `accord extract Assets.car png/` | writes the 8-bit image renditions as PNG |

### Output and options

accord prints the `actool` compilation-results plist and exits 0; errors exit 1, or 2 when
`--compile` or the document is missing. `accord --help` lists every option. Differences from
`actool`:

- `--xcode-version 26|27` (accord only, default 27) picks the actool build whose output to
  reproduce: Xcode 26.6 or 27.0.
- `--enable-icon-stack-fallback-generation` with a value read as NO (`NO`, `disabled`) leaves
  out the pre-rendered `.icon` icons with `--xcode-version 26` and is ignored with 27.
- `--output-format binary1` prints the XML plist.
- `--warnings`, `--errors`, `--notices`, `--compress-pngs`, `--skip-app-store-deployment`,
  `--enable-on-demand-resources`, `--alternate-app-icon` and `--force-png` are ignored.
- `--print-contents` prints nothing.
- `--generate-objc-asset-symbols` with `--bundle-identifier` writes only the symbols header, plus
  the index with `--generate-asset-symbol-index`.
- Options `--help` doesn't list, such as `--launch-image`, exit 2.

## What compiles

- Image sets (PNG, JPEG, SVG, PDF), colour sets, data sets.
- App icons, multi-size or single 1024, with dark and tinted variants.
- Icon Composer `.icon` bundles for macOS and iOS.
- Atlases packed the way `actool` packs them.
- ICC-tagged PNGs, converted to sRGB, plus the 16-bit copy P3 screens load when a wide-gamut image
  has colours sRGB can't show, or when a 16-bit image is gray.

Known differences from `actool`:

- Below macOS 11 and iOS 14, LZFSE where `actool` may use deepmap2 or another compression;
  CoreUI reads both.
- No wide-gamut copies of icons rendered from an `.icon`.
- The `.icns` made from an `.icon` holds its first layer image, not the rendered icon.
- JPEGs are stored as they are; `actool` drops their EXIF `YCbCrPositioning` tag.
- PDFs are stored as they are; `actool` rewrites them.
- `.icon` pre-renders approximate Liquid Glass, with flat `automatic-gradient` backgrounds and no
  backdrop blur or edge light on frosted layers; iOS 27 draws the icon from the layer stack anyway.

The full list, by part, is in [`docs/README.md`](docs/README.md).

## Testing against Apple's output

`tests/corpus/` holds catalogs compiled by Apple's `actool` from open-source projects, picked so
each covers something the others don't, many with their inputs. `tests/corpus_parity.rs` compiles
those inputs and diffs the result with Apple's; known differences live in
`tests/corpus/expectations/`, and a new one fails the test. Every image is also scored against
Apple's pixels; a score above its budget in `tests/corpus/pixels/` fails the test.

```sh
git lfs pull
cargo test --release
```

## More

[`docs/README.md`](docs/README.md) maps accord's modules to the specs it follows:

- [`docs/format.md`](docs/format.md): `.car` layout, renditions, key attributes.
- [`docs/codecs.md`](docs/codecs.md): image payloads and their compressions.
- [`docs/atlas-packing.md`](docs/atlas-packing.md): how `actool` packs atlases.
- [`docs/app-icons.md`](docs/app-icons.md): app icons, loose icon files, partial plist.
- [`docs/icon-bundle.md`](docs/icon-bundle.md): what `actool` writes for an Icon Composer `.icon`.
- [`docs/icon-rendering.md`](docs/icon-rendering.md): what its pre-rendered icons look like.

## License

MIT, see [`LICENSE`](LICENSE). Corpus files keep their projects' licences, listed in
[`tests/corpus/README.md`](tests/corpus/README.md).
