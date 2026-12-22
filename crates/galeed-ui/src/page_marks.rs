#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageMark {
    Bell,
    Scale,
}

impl PageMark {
    pub const ALL: [PageMark; 2] = [PageMark::Bell, PageMark::Scale];
}

fn h(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    points.iter().map(|(x, y)| (x / 24.0, y / 24.0)).collect()
}

fn arc24(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    arc(cx * 16.0 / 24.0, cy * 16.0 / 24.0, r * 16.0 / 24.0, from, to)
}

fn g(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    points.iter().map(|(x, y)| (x / 16.0, y / 16.0)).collect()
}

fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    let n = 16;
    (0..=n)
        .map(|k| {
            let a = (from + (to - from) * k as f32 / n as f32).to_radians();
            ((cx + r * a.cos()) / 16.0, (cy + r * a.sin()) / 16.0)
        })
        .collect()
}

pub fn path(m: PageMark) -> Vec<Vec<(f32, f32)>> {
    match m {
        PageMark::Bell => {
            let mut body = arc(8.0, 6.0, 4.0, 180.0, 360.0);
            body.extend(g(&[(12.0, 9.0), (13.0, 11.0), (3.0, 11.0), (4.0, 9.0), (4.0, 6.0)]));
            vec![body, arc(8.0, 13.0, 2.0, 0.0, 180.0)]
        }
        PageMark::Scale => {
            let pan = |x: f32| {
                let mut v = h(&[(x, 7.0), (x - 3.5, 14.0)]);
                v.extend(arc24(x, 14.0, 3.5, 180.0, 0.0));
                v.extend(h(&[(x, 7.0)]));
                v
            };
            vec![h(&[(12.0, 3.0), (12.0, 21.0)]), h(&[(5.0, 7.0), (19.0, 7.0)]), pan(7.5), pan(16.5), h(&[(8.0, 21.0), (16.0, 21.0)])]
        }
    }
}
