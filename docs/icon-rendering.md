# Pre-rendered icon look

actool flattens an Icon Composer icon into plain images: the pre-rendered app icons listed in
[app-icons.md](app-icons.md). This page describes what those images look like, so that a renderer
can reproduce them. The bundle structure and `icon.json` semantics are in
[icon-bundle.md](icon-bundle.md).

The facts come from measuring actool output: public bundles (feishin, scrumdinger,
KeepingYouAwake, tagspaces, Rectangle, transmission), test bundles that vary one property at a
time, compiled with actool on macOS and compared pixel by pixel (`tools/probe_*.py`, which need
macOS and actool, Xcode build not recorded), and the corpus catalogs in `tests/corpus/`, cited
with the Xcode build that compiled them. Numbers marked as a model are a fit to those
measurements.

## Canvas

- **macOS**: the icon is a squircle on a transparent square, inset 100/1024 of the edge on every
  side, with a drop shadow around it and light along its inner edge. Model: the superellipse
  `|x/a|⁵ + |y/a|⁵ = 1`, which fits actool's alpha mask to about 2 px (the best circular-arc
  rounded rectangle fits to about 7 px).
- **iOS**: a full-bleed square with no clip and no shadow. The frosted samples show edge light
  ([Edge light (iOS)](#edge-light-ios)); no glass-free sample shows whether other icons get it.
- Layers and the background gradient span a content box of 824/1024 of the canvas, centred on
  macOS (measured with marker squares, and on tagspaces' positioned layer). On iOS the layers span
  the whole canvas; utm-remote's background gradient (Xcode 27.1) ends short of it, around
  x = 900.

## Background

- A `solid` fill paints its flat colour.
- A gradient runs from its first stop at the top of the content box to its last stop at the
  bottom. `orientation` gives the direction only: feishin's 1.0 to 0.3 covers the whole box, as a
  0 to 1 gradient does.
- Colours interpolate linearly in their components (a black to white probe has its midpoint at
  127).
- An `automatic-gradient` is not flat. readinglist's white (Xcode 26.6) stays white over about
  the top third, then darkens linearly to about 0.90 at the bottom. zettlr's green (Xcode 26.0)
  starts lighter at the top and reaches its colour about two thirds down, flat below. No
  rule covering both is known.

## Layers

- Layers are drawn back to front, each at its own aspect ratio.
- A layer is drawn at 824/1024 of its own size in points (a 512-pt viewBox gives 413 px at 1024,
  a 1024-pt one 824 px), centred, then scaled by layer scale × group scale and moved by
  (layer translation × group scale + group translation) × 824/1024. Marker sweeps across scale,
  translation, viewBox size and aspect match this to the pixel.
- A layer's `solid` fill colours its shape.
- Model: a `linear-gradient` fill runs from its first stop at the top of the layer's drawn area
  to its last stop at the bottom, or along `orientation` across that area (utm-remote's dark
  rings: light green at the top, dark green at the bottom).
- Model: blend modes (`normal`, `multiply`, `screen`, `overlay`, `soft-light`, `hard-light`,
  `darken`, `lighten`) follow the W3C separable blend definitions, and opacity scales the layer's
  alpha. Both can differ per appearance.

## Glass

A layer with `glass: true` renders as glass; `glass: false` opts out. A layer without the key
renders as glass when another layer of its group is glass (scrumdinger) or when its group's
translucency is enabled (the unkeyed layers of sentinel, Xcode 26.1, and utm-remote, Xcode 27.1,
let the background through). The catalog marks every layer without `glass: false` as glass
([icon-bundle.md](icon-bundle.md#stacks-and-groups)).

- **Frosted** (the group's translucency enabled): the glass layers keep their colours and fade
  from top to bottom over their frame, the whole rectangle of the layers' images as placed on the
  canvas.
  - At depth `t` into the frame (0 at its top edge, 1 at its bottom edge) the image is drawn at
    opacity `smoothstep(1 − v·t)`, with `v` the group's translucency value and
    `smoothstep(u) = u²(3 − 2u)`. Model: the faded group is then drawn over what is below it
    with normal blending, each layer's blend mode applying within its group.
  - sentinel (value 0.5) follows the curve within 0.02 at 1024, in 64-row bands from y 192 to
    831.
  - The frame includes transparent margins. readinglist's glasses (Xcode 26.6, value 0.5) have a
    margin of 9 % of the image height above and below; at y 608 to 639 Apple's opacity is 0.59,
    the image rectangle gives 0.60 and the opaque area would give 0.54.
  - vlc (Xcode 27.0 beta) at value 0.2 shows almost no fade.
  - Model, supported by openutau (Xcode 26.0.1), whose three layers overlap: a group's
    consecutive glass layers are combined first and fade as one image, so a lower layer does not
    show through an upper one; a `glass: false` layer between them splits the group. The frame is
    the rectangle around the combined layers' frames (openutau's and utm-remote's layers share one
    frame within 3 px, so the corpus cannot tell it from a per-layer frame).
- **Opaque** (translucency disabled): the layer keeps its colours with blacks lifted toward a
  floor of 45/255 (KeepingYouAwake's black cup renders 45), and is flat otherwise. `specular`
  makes no difference.
- **Layer shadow**: a glass layer whose group shadow is `layer-color` or `neutral` darkens the
  background below it by `(1 − colour)`, peaking at about 0.49 × opacity (`layer-color`) or
  0.10 × opacity (`neutral`). Model: offset 12 px down, Gaussian σ 17 px, at 1024.

## Icon shadow (macOS)

The squircle casts the same shadow whatever the groups' `shadow` settings (`none`, absent and
`layer-color` give the same halo). Measured alpha outside the edge at 1024: 16, 11, 6 above and
37, 31, 22, 12 below, at 4, 8, 14 and 22 px; it fades out about 45 px from the edge. Model: a
black squircle, offset 9/1024 down, Gaussian σ 17/1024 of the edge, alpha 0.245.

## Edge light (macOS)

White light is added in linear light inside the squircle edge, fading to nothing about 16 px in,
brightest at the top left; all four edges brighten. Measured strength at the edge: about 0.34 at
the top and left, 0.23 at the bottom and right. Model: `L0 = 0.286 + 0.083·d`, with `d` the
outward edge normal's projection on the top-left diagonal, falling linearly to 0 at 16.5 px.

## Edge light (iOS)

The Any and Dark looks of the frosted iOS samples, utm-remote (Xcode 27.1) and openutau (Xcode
26.0.1), carry light along the four canvas edges; their Tintable looks have none.

- Over the middle half of each edge, at 1024, the luminance rises by 27 to 83 levels at the edge,
  by 15 to 40 at 10 px, and is back to the background by 24 px.
- Left edges are brighter than right ones (openutau 70 against 40, utm-remote 61 against 41);
  top against bottom follows the background, since bright colours clip.
- At the corners the light follows a rounded square instead of the canvas: the lit area starts
  123 px down the left edge and 130 px along the top edge, and meets the diagonal 53 px in. Model:
  corners `|u|^1.3 + |v|^1.3 = 1` spanning 126 px. The top-left and bottom-right corners are lit
  most (+70 to +110 on utm-remote's dark look), the other two least (+10 to +29).
- Model: at depth `d` from that rounded square, with `f` the cosine between the edge's outward
  normal and the direction to the top left, `0.22·(1 − 0.075·d)·(lit(f) + lit(−f))` for `d` below
  10 px, with `lit(f) = clamp((f + 0.5)/1.5)`, plus `w·p/(1 + 10.5·(1 − p))` with
  `p = clamp(f)·(1 − d/40)`, `w` 0.55 toward the top left and 0.275 away, is added to every
  encoded channel. From the edge to 9 px in it leaves the two samples within 30 levels of actool,
  mostly within 15.

## Pixel noise

Xcode 26.6 and 27.1 output carries noise of ±1 in each colour channel, independent per channel
and centred on the true value (R above B as often as below). Channels differ by 1 on about 42 % of
the visible pixels of readinglist's 1024 macOS icon and by 2 on about 3 %; utm-remote's Tintable
iOS icon differs by 1 on about 21 %. openutau's Tintable icon, from Xcode 26.0.1, has none.

## Properties with little or no static effect

Measured in the probes, over a `solid` fill:

- `specular`: true and false give identical images.
- `lighting` (`individual`, `combined`): identical images.
- `blur-material`: not a backdrop blur (a striped backdrop stays sharp behind it). It changes the
  image by at most 9/255, raises the frosted layer's edge contrast (1 at 0, 7 at 2), and stops
  changing at 2 (5 and 20 give the same image as 2).

## Not captured by the model

- actool's squircle corners are slightly fuller than n = 5, which leaves a 1 px anti-aliasing
  ring.
- At 128 pt (256 px), actool draws the icon 1 px larger (margin 24 instead of 25).
- A thin bright band, about 30 px, along the top edge of the squircle.
- Frosted glass over a `solid` fill. The probes show a colourless relief, not the fade above:
  - with the group's shadow `layer-color`, every channel of what is behind the layer darkens by
    `D·(1 − colour)`, with `D = 63.5/255`, the same for any background (0.3 to 0.9), colour,
    position and translucency value above 0, so the value only switches the tint on; overlapping
    tinted layers add up (a blue and a red group overlap in dark purple);
  - with any other shadow kind, the background under the body darkens by a flat 12.7/255, and
    the layer's inner detail is flattened (input luminance 80 to 240 changes the result by about
    2/255);
  - the edge is feathered like a Gaussian of σ ≈ 19 px at 1024, at every size: monotonic with no
    rim, its 10 to 90 % width about 48 px for circles of radius 320 and 160;
  - overlapping glass layers merge into one relief with either `lighting` value.

  No corpus sample has a solid fill, so the probes and the fade cannot be compared on one build.
- The upper half of readinglist's frosted glasses is 20 to 30 levels lighter than the fade gives
  (y 384 to 543 at 1024), falling to about 2 levels at y 608.
- Light at the edges of frosted layers, measured as luminance against the layer's core 24 to 30 px
  in, at 1024. readinglist's (Xcode 26.6) top edges rise by 20 to 31 levels, peaking 10 px in;
  vlc's (Xcode 27.0 beta) bottom edges by 25 to 30 from 1 to 9 px in; utm-remote's (Xcode 27.1)
  edges darken by 20 to 35 levels within 6 px.
- The iOS edge light reaches about 16 px in, 15 to 35 levels above the model between 10 and 16
  px; the model's band stops at 10 px with a step of about 10 levels.
