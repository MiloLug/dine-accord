//! Compiles each corpus pair and checks it against Apple's catalog: the structural diff against
//! `tests/corpus/expectations/<name>.txt`, the pixel scores against `tests/corpus/pixels/<name>.txt`.
//! A new difference or a higher score fails; `ACCORD_UPDATE_EXPECTATIONS=1` rewrites both.

mod common;

use accord::car_read::{attribute_name, diff, normalize_name, Car, Payload, Rendition};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn read_car(path: &Path) -> Car {
    Car::parse(&common::read(path)).unwrap_or_else(|e| panic!("{}: {e:#}", path.display()))
}

#[test]
fn compiled_pairs_match_apple() {
    let root = common::root();
    let update = std::env::var_os("ACCORD_UPDATE_EXPECTATIONS").is_some();
    let mut failures = Vec::new();
    let mut scores = Vec::new();

    for s in common::samples().iter().filter(|s| s.app_icon.is_some()) {
        let apple = read_car(&root.join("samples").join(&s.name).join("Assets.car"));
        let out = tempfile::TempDir::new().unwrap();
        let ours = read_car(&common::compile_pair(s, &apple, out.path()));
        // CoreUI reads rows at TLV 1007's stride: a payload our reader can't decode is broken.
        for r in &ours.renditions {
            if let Payload::Celm { error: Some(e), .. } = &r.payload {
                failures.push(format!("{}: {} undecodable: {e}", s.name, r.name));
            }
        }

        let stem = s.name.replace('/', "_");
        let pixels = compare_pixels(&apple, &ours);
        scores.extend(sample_score(&pixels).map(|v| (s.name.clone(), v)));
        let got: BTreeMap<String, Line> = pixels.into_iter().map(|(k, c)| (k, c.line)).collect();
        let file = root.join("pixels").join(format!("{stem}.txt"));
        let known = std::fs::read_to_string(&file).map(|t| parse_budgets(&t)).unwrap_or_default();
        if update {
            raised(&known, &got).iter().for_each(|l| println!("{}: budget {l}", s.name));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, format_budgets(&got)).unwrap();
        } else {
            let (over, lower) = check_budgets(&known, &got);
            if lower > 0 {
                eprintln!("{}: {lower} pixel budgets could be lowered; rerun with ACCORD_UPDATE_EXPECTATIONS=1", s.name);
            }
            failures.extend(over.iter().map(|f| format!("{}: pixels {f}", s.name)));
        }

        let got: BTreeSet<String> = diff(&apple, &ours).into_iter().collect();
        let file = root.join("expectations").join(format!("{stem}.txt"));
        let known: BTreeSet<String> = std::fs::read_to_string(&file)
            .map(|t| t.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        if update {
            let text: String = got.iter().map(|l| format!("{l}\n")).collect();
            std::fs::write(&file, text).unwrap();
            continue;
        }
        let gone = known.difference(&got).count();
        if gone > 0 {
            eprintln!("{}: {gone} known differences no longer occur; rerun with ACCORD_UPDATE_EXPECTATIONS=1", s.name);
        }
        let new: Vec<&String> = got.difference(&known).collect();
        if !new.is_empty() {
            failures.push(format!("{}: {} new differences:\n  {}", s.name, new.len(),
                new.iter().take(40).map(|l| l.as_str()).collect::<Vec<_>>().join("\n  ")));
        }
    }
    if update {
        // Each sample weighs the same; iOS is the platform Dine ships.
        let mean = |v: Vec<f64>| v.iter().sum::<f64>() / v.len().max(1) as f64;
        scores.iter().for_each(|(n, v)| println!("score {n}: {v:.4}"));
        println!("score corpus: {:.4}", mean(scores.iter().map(|s| s.1).collect()));
        println!("score ios: {:.4}", mean(scores.iter().filter(|s| s.0.starts_with("ios/")).map(|s| s.1).collect()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A rendition's pixel comparison, as stored in a budget file.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Score { mae: f64, tile: f64 },
    /// A size mismatch or a skip, kept verbatim.
    Note(String),
}

struct Compared {
    line: Line,
    /// For a pre-render or an atlas, its key without the Idiom: iOS repeats an icon per idiom.
    scored_as: Option<String>,
}

/// The non-zero key attributes in id order and the name with its per-build part normalized.
fn rendition_key(car: &Car, r: &Rendition, skip_attr: Option<u16>) -> String {
    let mut attrs: Vec<(u16, u16)> = car.keyformat.iter().copied().zip(r.key.iter().copied()).collect();
    attrs.retain(|&(a, v)| v != 0 && Some(a) != skip_attr);
    attrs.sort();
    let attrs: Vec<String> = attrs.iter().map(|&(a, v)| format!("{}={v}", attribute_name(a))).collect();
    format!("{} {}", attrs.join(" "), normalize_name(&r.name))
}

/// Why a rendition with an image payload has no 8-bit pixels to compare.
fn undecodable(r: &Rendition) -> Option<String> {
    match (&r.payload, r.rgba8()) {
        (_, Some(_)) => None,
        _ if !["ARGB", "GA8 "].contains(&r.pixel_format.as_str()) => Some(r.pixel_format.trim().to_string()),
        (Payload::Celm { compression, .. }, None) => Some(format!("compression {compression}")),
        _ => Some("undecodable".into()),
    }
}

/// Every image rendition of either catalog, paired by key. Links (layout 1003) carry no pixels.
fn compare_pixels(apple: &Car, ours: &Car) -> BTreeMap<String, Compared> {
    const IDIOM: u16 = 15;
    let index = |car: &Car| -> BTreeMap<String, usize> {
        car.renditions
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r.payload, Payload::Celm { .. }) && r.layout != 1003)
            .map(|(i, r)| (rendition_key(car, r, None), i))
            .collect()
    };
    let (ia, io) = (index(apple), index(ours));
    let mut out = BTreeMap::new();
    for key in ia.keys().chain(io.keys()).collect::<BTreeSet<_>>() {
        let (a, o) = (ia.get(key).map(|&i| &apple.renditions[i]), io.get(key).map(|&i| &ours.renditions[i]));
        let skip = |why: String| Line::Note(format!("skip {why}"));
        let line = match (a, o) {
            (None, _) => skip("actool missing".into()),
            (_, None) => skip("accord missing".into()),
            (Some(a), Some(o)) => match (undecodable(a), undecodable(o)) {
                (Some(why), _) => skip(format!("actool {why}")),
                (_, Some(why)) => skip(format!("accord {why}")),
                _ if (a.width, a.height) != (o.width, o.height) => {
                    Line::Note(format!("size {}x{} vs {}x{}", a.width, a.height, o.width, o.height))
                }
                _ => {
                    let (mae, tile) = score(&a.rgba8().unwrap(), &o.rgba8().unwrap(), a.width as usize, a.height as usize);
                    Line::Score { mae, tile }
                }
            },
        };
        let r = a.or(o).unwrap();
        let car = if a.is_some() { apple } else { ours };
        let scored = r.layout == 1004 || normalize_name(&r.name) != r.name;
        let scored_as = scored.then(|| rendition_key(car, r, Some(IDIOM)));
        out.insert(key.clone(), Compared { line, scored_as });
    }
    out
}

/// The mean `mae` of a sample's pre-renders and atlases, idiom copies of one score counted once.
fn sample_score(pixels: &BTreeMap<String, Compared>) -> Option<f64> {
    let maes: BTreeSet<(&str, u64)> = pixels
        .values()
        .filter_map(|c| match (&c.scored_as, &c.line) {
            (Some(k), Line::Score { mae, .. }) => Some((k.as_str(), mae.to_bits())),
            _ => None,
        })
        .collect();
    let sum: f64 = maes.iter().map(|&(_, m)| f64::from_bits(m)).sum();
    (!maes.is_empty()).then(|| sum / maes.len() as f64)
}

/// Budgets the update raises or replaces, as `key: old -> new`.
fn raised(known: &BTreeMap<String, Line>, got: &BTreeMap<String, Line>) -> Vec<String> {
    got.iter()
        .filter(|(k, g)| match (known.get(*k), g) {
            (Some(Line::Score { mae: bm, tile: bt }), Line::Score { mae, tile }) => {
                steps(*mae) > steps(*bm) || steps(*tile) > steps(*bt)
            }
            (Some(old), g) => old != *g,
            (None, _) => !known.is_empty(),
        })
        .map(|(k, g)| {
            let old = known.get(k).map_or("none".into(), format_line);
            format!("{k}: {old} -> {}", format_line(g))
        })
        .chain(known.iter().filter(|(k, _)| !got.contains_key(*k)).map(|(k, b)| format!("{k}: {} -> none", format_line(b))))
        .collect()
}

/// Budgets are stored rounded up to this step; a score fails only past its budget plus `SLACK`.
const STEP: f64 = 0.1;
const SLACK: f64 = 0.05;

/// Rendition keys hold spaces (attributes, then a name that may have its own), so a tab ends them.
const SEP: char = '\t';

/// Mean |Δ| of the premultiplied channels, in levels, and the worst cell of an 8×8 grid. Both
/// images are box-averaged to about 128 px first, which cancels both compilers' ±1 render noise.
fn score(a: &[u8], b: &[u8], w: usize, h: usize) -> (f64, f64) {
    let k = (w.min(h) / 128).max(1);
    let (dw, dh) = (w.div_ceil(k), h.div_ceil(k));
    let mut sum = vec![[0f64; 4]; dw * dh];
    let mut count = vec![0u32; dw * dh];
    for y in 0..h {
        for x in 0..w {
            let (i, j) = ((y * w + x) * 4, (y / k) * dw + x / k);
            let (pa, pb) = (a[i + 3] as f64, b[i + 3] as f64);
            for c in 0..3 {
                sum[j][c] += (a[i + c] as f64 * pa - b[i + c] as f64 * pb) / 255.0;
            }
            sum[j][3] += pa - pb;
            count[j] += 1;
        }
    }
    let cell: Vec<f64> = sum
        .iter()
        .zip(&count)
        .map(|(s, &n)| s.iter().map(|d| (d / n as f64).abs()).sum::<f64>() / 4.0)
        .collect();
    let mae = cell.iter().sum::<f64>() / cell.len() as f64;
    let mut tile = 0f64;
    for ty in 0..8 {
        for tx in 0..8 {
            let (x0, x1, y0, y1) = (tx * dw / 8, (tx + 1) * dw / 8, ty * dh / 8, (ty + 1) * dh / 8);
            if x0 == x1 || y0 == y1 {
                continue;
            }
            let s: f64 = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y, x))).map(|(y, x)| cell[y * dw + x]).sum();
            tile = tile.max(s / ((x1 - x0) * (y1 - y0)) as f64);
        }
    }
    (mae, tile)
}

/// `v` rounded up to whole steps; the epsilon keeps a stored budget (3.0 is 30.000…04 steps) put.
fn steps(v: f64) -> i64 {
    (v / STEP - 1e-9).ceil() as i64
}

fn format_line(line: &Line) -> String {
    match line {
        Line::Score { mae, tile } => format!("mae={:.1} tile={:.1}", steps(*mae) as f64 * STEP, steps(*tile) as f64 * STEP),
        Line::Note(n) => n.clone(),
    }
}

fn format_budgets(lines: &BTreeMap<String, Line>) -> String {
    lines.iter().map(|(k, l)| format!("{k}{SEP}{}\n", format_line(l))).collect()
}

fn parse_budgets(text: &str) -> BTreeMap<String, Line> {
    let parse = |v: &str| -> Option<Line> {
        let (mae, tile) = v.strip_prefix("mae=")?.split_once(" tile=")?;
        Some(Line::Score { mae: mae.parse().ok()?, tile: tile.parse().ok()? })
    };
    text.lines()
        .filter_map(|l| l.split_once(SEP))
        .map(|(k, v)| (k.to_string(), parse(v).unwrap_or_else(|| Line::Note(v.to_string()))))
        .collect()
}

/// Failures, and how many budgets the new scores would lower.
fn check_budgets(known: &BTreeMap<String, Line>, got: &BTreeMap<String, Line>) -> (Vec<String>, usize) {
    let mut failures = Vec::new();
    let mut lower = 0;
    for (k, want) in known {
        match (want, got.get(k)) {
            (_, None) => failures.push(format!("{k}: {} no longer compared", format_line(want))),
            (Line::Score { mae: bm, tile: bt }, Some(Line::Score { mae, tile })) => {
                if *mae > bm + SLACK || *tile > bt + SLACK {
                    failures.push(format!("{k}: mae {mae:.2} tile {tile:.2} over budget {}", format_line(want)));
                } else if steps(*mae) < steps(*bm) || steps(*tile) < steps(*bt) {
                    lower += 1;
                }
            }
            (_, Some(g)) if g != want => failures.push(format!("{k}: {} now {}", format_line(want), format_line(g))),
            _ => {}
        }
    }
    for (k, g) in got.iter().filter(|(k, _)| !known.contains_key(*k)) {
        failures.push(format!("{k}: {} has no budget", format_line(g)));
    }
    (failures, lower)
}

fn solid(w: usize, h: usize, px: [u8; 4]) -> Vec<u8> {
    px.repeat(w * h)
}

#[test]
fn identical_images_score_zero() {
    let a = solid(256, 256, [10, 200, 30, 255]);
    assert_eq!(score(&a, &a, 256, 256), (0.0, 0.0));
}

#[test]
fn uniform_shift_scores_its_size() {
    let (mae, tile) = score(&solid(256, 256, [100; 4]), &solid(256, 256, [110, 110, 110, 100]), 256, 256);
    // Premultiplied by 100/255, three channels of four differ.
    let want = 10.0 * 100.0 / 255.0 * 3.0 / 4.0;
    assert!((mae - want).abs() < 1e-9 && (tile - want).abs() < 1e-9, "{mae} {tile}");
}

#[test]
fn render_noise_averages_out() {
    let a = solid(256, 256, [100, 100, 100, 255]);
    let b: Vec<u8> = (0..256 * 256)
        .flat_map(|i| {
            let v = if (i % 256 + i / 256) % 2 == 0 { 101 } else { 99 };
            [v, v, v, 255]
        })
        .collect();
    let (mae, tile) = score(&a, &b, 256, 256);
    assert!(mae < 0.01 && tile < 0.01, "{mae} {tile}");
}

#[test]
fn local_loss_shows_in_tile() {
    let a = solid(256, 256, [0, 0, 0, 255]);
    let mut b = a.clone();
    for y in 0..32 {
        for x in 0..32 {
            b[(y * 256 + x) * 4..][..3].copy_from_slice(&[200; 3]);
        }
    }
    let (mae, tile) = score(&a, &b, 256, 256);
    assert!(mae < 3.0, "{mae}");
    assert!((tile - 150.0).abs() < 1e-9, "{tile}");
}

#[test]
fn transparent_colour_is_ignored() {
    assert_eq!(score(&solid(64, 64, [255, 0, 0, 0]), &solid(64, 64, [0, 0, 255, 0]), 64, 64), (0.0, 0.0));
}

#[test]
fn tiny_image_scores() {
    let (mae, tile) = score(&solid(3, 2, [0, 0, 0, 255]), &solid(3, 2, [4, 4, 4, 255]), 3, 2);
    assert!((mae - 3.0).abs() < 1e-9 && (tile - 3.0).abs() < 1e-9, "{mae} {tile}");
}

#[test]
fn budgets_round_up_and_round_trip() {
    let got = BTreeMap::from([
        ("Scale=1 a.png".to_string(), Line::Score { mae: 1.21, tile: 3.0 }),
        ("Scale=2 b c.png".to_string(), Line::Note("skip actool RGBW".into())),
    ]);
    let text = format_budgets(&got);
    assert_eq!(text, "Scale=1 a.png\tmae=1.3 tile=3.0\nScale=2 b c.png\tskip actool RGBW\n");
    let back = parse_budgets(&text);
    assert_eq!(back["Scale=1 a.png"], Line::Score { mae: 1.3, tile: 3.0 });
    assert_eq!(back["Scale=2 b c.png"], got["Scale=2 b c.png"]);
}

#[test]
fn budgets_ratchet() {
    let known = parse_budgets("k1\tmae=1.0 tile=2.0\nk2\tmae=1.0 tile=2.0\nk3\tskip actool RGBW\nk4\tsize 1x1 vs 2x2\n");
    let sc = |mae, tile| Line::Score { mae, tile };
    let mut got = BTreeMap::from([
        ("k1".to_string(), sc(1.04, 2.0)),
        ("k2".to_string(), sc(0.5, 1.0)),
        ("k3".to_string(), Line::Note("skip actool RGBW".into())),
        ("k4".to_string(), Line::Note("size 1x1 vs 2x2".into())),
    ]);
    assert_eq!(check_budgets(&known, &got), (vec![], 1), "within 0.05 passes, k2 could shrink");

    got.insert("k1".into(), sc(1.06, 2.0));
    assert_eq!(check_budgets(&known, &got).0.len(), 1, "mae rose");
    got.insert("k1".into(), sc(1.0, 2.06));
    assert_eq!(check_budgets(&known, &got).0.len(), 1, "tile rose");
    got.insert("k1".into(), sc(1.0, 2.0));

    got.insert("k3".into(), sc(0.0, 0.0));
    assert_eq!(check_budgets(&known, &got).0.len(), 1, "a skip that turns into a score changed kind");
    got.insert("k3".into(), Line::Note("skip actool RGBW".into()));

    got.remove("k4");
    assert_eq!(check_budgets(&known, &got).0.len(), 1, "stored line gone");
    got.insert("k4".into(), Line::Note("size 1x1 vs 2x2".into()));

    got.insert("k5".into(), sc(0.0, 0.0));
    assert_eq!(check_budgets(&known, &got).0.len(), 1, "compared key without a budget");
}
