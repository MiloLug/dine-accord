# accord internals

How accord is put together: the modules that turn `.xcassets` and `.icon` inputs into
`Assets.car`, which spec each part follows, its tests, and where its output still differs from
actool's. The specs describe actool's output and nothing of accord; the README at the repo root
covers installing and running it.

| Spec | Covers |
|---|---|
| [format.md](format.md) | BOM container, CoreUI blocks, renditions, TLVs, key attributes |
| [codecs.md](codecs.md) | image payloads: CELM, LZFSE, deepmap2, pixel formats |
| [atlas-packing.md](atlas-packing.md) | which images actool packs and how it lays out atlases |
| [app-icons.md](app-icons.md) | app-icon renditions, pre-rendered icons, loose files, partial plist |
| [icon-bundle.md](icon-bundle.md) | Icon Composer `.icon` bundles: facets, palette, stacks, groups |
| [icon-rendering.md](icon-rendering.md) | what actool's pre-rendered `.icon` images look like |

## Pipeline

One `accord --compile` run:

1. `main.rs` parses the actool-compatible command line, or runs `inspect`, `diff`, `extract` or
   the asset-symbols mode. `--xcode-version` picks the actool build to reproduce, Xcode 26.6 or
   27.0 (the default); `xcode.rs` holds what depends on the build.
2. `compiler.rs` handles the invocation: each `.icon` goes to `icon_bundle.rs`, everything else
   to `catalog.rs`; it also writes the loose iOS icons, the `.icns` and the partial plist.
3. `catalog.rs` parses an `.xcassets` into renditions. `color.rs` converts ICC-tagged images to
   sRGB and makes the DisplayGamut copies; `svg_raster.rs` and `pdf_raster.rs` rasterise
   vectors.
4. `icon_bundle.rs` turns an `.icon` into its palette, stacks, groups, layer images and
   pre-rendered icons, with `icon_json.rs` (the `icon.json` model), `icon_effects.rs`
   (properties resolved per appearance) and `icon_render.rs` (squircle, shadow, gradient,
   lighting).
5. `assemble.rs` builds one catalog from every document of the run: atlases through
   `packer.rs`, the key format, the CSIs, BITMAPKEYS and the trees.
6. `car.rs` writes the CoreUI blocks, CSI headers and TLVs and picks each payload's compression;
   `deepmap2.rs` is the deepmap2 codec; `bom.rs` writes the BOMStore file.

`icns.rs` writes `.icns` files, `symbols.rs` the Objective-C and Swift asset symbols, and
`name_hash.rs` the identifier hash. `car_read.rs` reads any `.car` for `inspect`, `diff` (rendition
names compared without their per-build part) and `extract` (8-bit images only; `RGBW` and `GA16`
are skipped).

## Parts

### Container and blocks

`bom.rs`, `car.rs`, `assemble.rs`, `xcode.rs` · spec [format.md](format.md) · tests
`bom_parity.rs`, `bom_layout.rs`, `car_parity.rs`, `corpus_inspect.rs`, `language_variants.rs`.

Differs from actool:
- The CoreUI version and the header and metadata strings are those of Xcode 26.6 or 27.0, never
  of another build. Storage 17 and schema 2 always.
- Blocks are allocated tree by tree: the entries in key order, then the leaf, then the tree
  header. actool allocates the tree headers and leaves first and the entries in its own order.
- tvOS, watchOS and Catalyst get key semantics 1 and the macOS key format.
- A localized image packed into an atlas gives the atlas its Localization, in the atlas key and in
  the link; no corpus sample has a packed localized image.

Written as actool's rule with no corpus sample to compare: fixed-key name trees with several
equal-length keys, and flag 0x40 on a set with one language direction.

### Image payloads

`car.rs` (choice), `deepmap2.rs` · spec [codecs.md](codecs.md) · tests `dmp2_regressions.rs`.

accord uses deepmap2 from macOS 11, iOS and tvOS 14 and watchOS 7 for payloads over 256 bytes,
except app icons and atlases made only of `ARGB` icons; otherwise chunked LZFSE from macOS 10.11,
iOS and tvOS 9 and watchOS 2; below that gzip (4 KiB and up), RLE (not for `GA16` and `RGBW`) or
raw. Simulator and visionOS targets use the macOS thresholds. Below macOS 11 and iOS 14, accord
writes LZFSE where actool may use deepmap2 or another compression. `car_read.rs` decodes raw, RLE,
gzip, LZFSE and deepmap2.

### Atlases

`packer.rs`, `assemble.rs` · spec [atlas-packing.md](atlas-packing.md) · tests
`packer_parity.rs`, `packing_regressions.rs`.

The sweep configurations and roothide's atlases match actool's; corpus atlases that differ hold
different images (pre-rendered `.icon` icons). accord counts `GA16` images as monochrome, and
writes sprite atlases (`.spriteatlas`, Part 127, TLV 1013 names); no corpus sample confirms
either.

### Asset catalogs

`catalog.rs`, `color.rs`, `svg_raster.rs`, `pdf_raster.rs` · spec [format.md](format.md) ·
tests `e2e_compile.rs`, `display_gamut.rs`, `jpeg_regressions.rs`.

Differs from actool: PDFs are stored as given (actool rewrites them); JPEGs keep their EXIF
`YCbCrPositioning` tag.

### App icons

`compiler.rs` (loose PNGs, plist), `catalog.rs` (renditions), `icns.rs` · spec
[app-icons.md](app-icons.md) · tests `ios_parity.rs`, `e2e_compile.rs`.

Without `--app-icon`, an `.icon` bundle's name is taken as the app icon, so the `.icns` and plist
keys are written; what actool does there is unverified. accord reads a YES/NO argument as YES
only when it starts with Y, y, T, t or 1-9 (after spaces, a sign and zeros). Any other value of
`--enable-icon-stack-fallback-generation` leaves out the `.icon` pre-renders under
`--xcode-version 26` only; the loose PNGs and the `.icns` are still written. The corpus shows the
switch working in Xcode 26.0 and 26.0.1 alone (`disabled` in moddable, `NO` in
emacs-liquid-glass).

### Icon Composer bundles

`icon_json.rs`, `icon_effects.rs`, `icon_bundle.rs` · spec [icon-bundle.md](icon-bundle.md) ·
tests `icon_bundle_e2e.rs`, `icon_bundle_robustness.rs`.

Differs from actool:
- The main facet is Part 220 whenever there are pre-rendered icons; actool gives some such
  catalogs 245.
- Under Xcode 27, a top-level `fill: "system-dark"` keeps both its gradients numbered; no sample
  shows what Xcode 27 names them.
- The f32 of TLV 1022 group entries and the Xcode 27 1020 group value are the group's
  `blur-material`; vlc, the one sample with a non-zero value, has the same 0.5 in
  `refractivity.depth`.
- The 1024 pt macOS pre-render is @1x, as from Xcode 26.1.
- Pre-renders get a noise pattern of accord's own, of the strength actool's Xcode 26.6 and 27.1
  output shows, under both `--xcode-version` values; a gray one is therefore `ARGB` like
  actool's. openutau, built by Xcode 26.0.1 whose renders have no noise, gets an `ARGB` Tintable
  icon where actool's is `GA8`. Pre-renders get no `RGBW` copies.
- The `.icns` holds the first layer image, not the rendered icon.
- PDF layers are not read.

### Pre-rendered icon look

`icon_render.rs`, `icon_bundle.rs` (layer stack), `svg_raster.rs` · spec
[icon-rendering.md](icon-rendering.md) · tests: the corpus pixel scores in `tests/corpus/pixels/`
and `icon_bundle.rs` unit tests.

Rendering uses resvg and tiny-skia. Shadow blurs are three box passes.

Differs from actool:
- An `automatic-gradient` background is drawn flat in its colour.
- SVG artwork colours stay sRGB under `color-space-for-untagged-svg-colors: display-p3` (vlc,
  openutau); no corpus pixel shows the difference, since vlc's layer fills replace them.
- On iOS the background gradient spans the whole canvas; actool's ends short of it (utm-remote,
  around x = 900, whose fill comes from `fill-specializations`).
- Frosted glass over a `solid` fill uses the same fade as over a gradient; the probes measured a
  colourless relief there ([icon-rendering.md](icon-rendering.md#not-captured-by-the-model)).
- Frosted layers get no backdrop blur and no light at their own edges, which actool draws
  ([icon-rendering.md](icon-rendering.md#not-captured-by-the-model)).
- iOS edge light is drawn only for stacks with frosted glass; the corpus has no glass-free iOS
  `.icon` to show whether actool lights others.

## Testing against actool

- `tests/corpus/` holds catalogs compiled by actool and, where public, their inputs
  ([tests/corpus/README.md](../tests/corpus/README.md)). `tests/corpus_parity.rs` compiles each
  pair, with `--xcode-version 27` for a catalog stamped CoreUI 1006 or later and 26 otherwise, and
  compares the result with actool's through `car_read::diff`; the differences it may
  show are listed in `tests/corpus/expectations/<sample>.txt`. A new difference fails the test, a
  vanished one prints a hint, and `ACCORD_UPDATE_EXPECTATIONS=1` rewrites the files.
- The same test scores every image rendition against actool's: both are box-averaged to about
  128 px, which cancels the ±1 render noise, then scored by the mean premultiplied difference and
  by the worst tile of an 8×8 grid, against per-image budgets in
  `tests/corpus/pixels/<sample>.txt`. Budgets are rounded up to 0.1 level; a score more than 0.05
  over its budget fails, and update mode rewrites them.
- `tools/compare_car.py A.car B.car --no-pixels` is a structural diff that runs anywhere. Its
  pixel comparison and the `tools/probe_*.py` scripts need macOS, actool and a
  `tools/extract_pixels` helper that is not in the repo. `tools/sweep_atlas_geometry.py` recorded
  `tools/atlas_sweep_dataset.json`, which `packer_parity.rs` reads.
