// MIT. Digit paths use a 36 x 60 centreline grid. Draw at 8x the target
// resolution so even a 16 px notification icon has smooth, legible numerals.
type Point = (f32, f32);
const SS: usize = 8;
const PATHS: [&[Point]; 11] = [
    &[
        (18., 0.),
        (26., 1.),
        (32., 7.),
        (35., 16.),
        (36., 30.),
        (35., 44.),
        (32., 53.),
        (26., 59.),
        (18., 60.),
        (10., 59.),
        (4., 53.),
        (1., 44.),
        (0., 30.),
        (1., 16.),
        (4., 7.),
        (10., 1.),
        (18., 0.),
    ],
    &[(4., 10.), (22., 0.), (22., 60.)],
    &[
        (1., 7.),
        (8., 2.),
        (17., 0.),
        (26., 1.),
        (33., 6.),
        (35., 13.),
        (34., 20.),
        (30., 27.),
        (3., 54.),
        (1., 60.),
        (36., 60.),
    ],
    &[
        (2., 4.),
        (12., 0.),
        (23., 0.),
        (30., 3.),
        (34., 9.),
        (34., 16.),
        (31., 22.),
        (23., 27.),
        (12., 28.),
        (23., 28.),
        (32., 32.),
        (36., 38.),
        (36., 46.),
        (33., 53.),
        (26., 58.),
        (16., 60.),
        (7., 59.),
        (0., 56.),
    ],
    &[
        (29., 60.),
        (29., 0.),
        (25., 0.),
        (-1., 40.),
        (-1., 43.),
        (39., 43.),
    ],
    &[
        (34., 0.),
        (4., 0.),
        (3., 25.),
        (14., 23.),
        (23., 24.),
        (31., 28.),
        (35., 35.),
        (35., 44.),
        (32., 52.),
        (25., 58.),
        (15., 60.),
        (6., 59.),
        (0., 56.),
    ],
    &[
        (32., 2.),
        (24., 0.),
        (15., 2.),
        (8., 8.),
        (3., 17.),
        (0., 30.),
        (0., 41.),
        (3., 51.),
        (9., 58.),
        (18., 60.),
        (27., 58.),
        (33., 52.),
        (36., 43.),
        (35., 35.),
        (31., 29.),
        (24., 25.),
        (15., 25.),
        (7., 29.),
        (1., 37.),
    ],
    &[(0., 0.), (36., 0.), (36., 4.), (10., 60.)],
    &[
        (18., 28.),
        (8., 24.),
        (3., 18.),
        (3., 10.),
        (7., 4.),
        (13., 1.),
        (18., 0.),
        (25., 1.),
        (31., 5.),
        (34., 11.),
        (33., 18.),
        (28., 24.),
        (18., 28.),
        (7., 33.),
        (1., 40.),
        (0., 46.),
        (3., 53.),
        (10., 58.),
        (18., 60.),
        (26., 58.),
        (33., 53.),
        (36., 46.),
        (35., 39.),
        (30., 33.),
        (18., 28.),
    ],
    &[
        (4., 58.),
        (12., 60.),
        (21., 58.),
        (28., 52.),
        (33., 43.),
        (36., 30.),
        (36., 19.),
        (33., 9.),
        (27., 2.),
        (18., 0.),
        (9., 2.),
        (3., 8.),
        (0., 17.),
        (1., 25.),
        (5., 31.),
        (12., 35.),
        (21., 35.),
        (29., 31.),
        (35., 23.),
    ],
    &[(0., 30.), (36., 30.)],
];

fn stroke(mask: &mut [bool], n: usize, a: Point, b: Point, r: f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let range = |u: f32, v: f32| ((u.min(v) - r) as usize)..((u.max(v) + r).ceil() as usize).min(n);
    for y in range(a.1, b.1) {
        for x in range(a.0, b.0) {
            let (u, v) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let t = ((u * dx + v * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            if (u - t * dx).powi(2) + (v - t * dy).powi(2) <= r * r {
                mask[y * n + x] = true;
            }
        }
    }
}

/// Top-down premultiplied BGRA, as required by CreateIconIndirect.
pub fn pixels(temp: Option<u32>, size: usize) -> Vec<u32> {
    let (top, bottom): ([u32; 3], [u32; 3]) = match temp {
        None => ([88, 92, 104], [54, 57, 66]),
        Some(80..) => ([240, 78, 78], [172, 30, 38]),
        Some(65..) => ([226, 142, 24], [176, 92, 8]),
        _ => ([44, 172, 102], [22, 118, 68]),
    };
    let text = temp.map(|v| v.to_string()).unwrap_or("-".into());
    let n = size * SS;
    let mut mask = vec![false; n * n];
    let center = n as f32 / 2.;
    let scale = n as f32 / 160.;
    let compact = text.len() > 2;
    let sx = scale * if compact { 0.78 } else { 1. };
    let sy = scale * if compact { 0.92 } else { 1. };
    let r = scale
        * if temp.is_none() {
            10.
        } else if compact {
            6.5
        } else {
            7.5
        };
    let step = scale * if compact { 46. } else { 62. };
    for (i, c) in text.bytes().enumerate() {
        let digit = if c == b'-' { 10 } else { (c - b'0') as usize };
        let origin = center + step * (i as f32 - (text.len() - 1) as f32 / 2.);
        let map = |(x, y): Point| (origin + (x - 18.) * sx, center + (y - 30.) * sy);
        for pair in PATHS[digit].windows(2) {
            stroke(&mut mask, n, map(pair[0]), map(pair[1]), r);
        }
        if digit == 1 {
            stroke(&mut mask, n, map((5., 60.)), map((35., 60.)), r);
        }
    }
    let mut out = vec![0; size * size];
    let corner = scale * 27.;
    let d = |i: usize| ((i as f32 + 0.5 - center).abs() - center + corner).max(0.);
    for y in 0..size {
        for x in 0..size {
            let (mut coverage, mut white) = (0u32, 0u32);
            for j in y * SS..(y + 1) * SS {
                for i in x * SS..(x + 1) * SS {
                    if d(j).powi(2) + d(i).powi(2) <= corner * corner {
                        coverage += 1;
                        white += mask[j * n + i] as u32;
                    }
                }
            }
            let count = (SS * SS) as u32;
            let average = |v: u32| (v + count / 2) / count;
            let channel = |k: usize| {
                let bg = (top[k] * (size - y) as u32 + bottom[k] * y as u32) / size as u32;
                average(white * 255 + (coverage - white) * bg)
            };
            out[y * size + x] = (average(coverage * 255) << 24)
                | (channel(0) << 16)
                | (channel(1) << 8)
                | channel(2);
        }
    }
    out
}
