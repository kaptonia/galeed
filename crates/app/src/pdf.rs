enum Op {
    Text { x: f32, y: f32, size: f32, text: String },
    Rect { x: f32, y: f32, w: f32, h: f32 },
}

pub struct Page {
    w: f32,
    h: f32,
    ops: Vec<Op>,
}

impl Page {
    pub fn new(w: f32, h: f32) -> Page {
        Page { w, h, ops: Vec::new() }
    }
    pub fn text(&mut self, x: f32, y: f32, size: f32, text: &str) {
        self.ops.push(Op::Text { x, y, size, text: text.to_string() });
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.ops.push(Op::Rect { x, y, w, h });
    }
    fn stream(&self) -> String {
        let mut s = String::new();
        for op in &self.ops {
            match op {
                Op::Text { x, y, size, text } => s.push_str(&format!("BT /F1 {size:.1} Tf {x:.2} {y:.2} Td <{}> Tj ET\n", utf16_hex(text))),
                Op::Rect { x, y, w, h } => s.push_str(&format!("{x:.2} {y:.2} {w:.2} {h:.2} re f\n")),
            }
        }
        s
    }
}

pub fn utf16_hex(text: &str) -> String {
    text.chars()
        .map(|c| {
            let u = u32::from(c);
            let u = if u > 0xFFFF { u32::from(b'?') } else { u };
            format!("{u:04X}")
        })
        .collect()
}

pub fn write(pages: &[Page]) -> Vec<u8> {
    let mut objs: Vec<String> = Vec::new();
    let first_page = 5;
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", first_page + i * 2)).collect();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()));
    objs.push("<< /Type /Font /Subtype /Type0 /BaseFont /STSong-Light /Encoding /UniGB-UCS2-H /DescendantFonts [4 0 R] >>".to_string());
    objs.push("<< /Type /Font /Subtype /CIDFontType0 /BaseFont /STSong-Light /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 2 >> /FontDescriptor << /Type /FontDescriptor /FontName /STSong-Light /Flags 6 /FontBBox [-25 -254 1000 880] /ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 880 /StemV 93 >> >>".to_string());
    for (i, p) in pages.iter().enumerate() {
        let content = first_page + i * 2 + 1;
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.0} {:.0}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content} 0 R >>", p.w, p.h));
        let s = p.stream();
        objs.push(format!("<< /Length {} >>\nstream\n{s}endstream", s.len()));
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

pub fn page_text(pdf: &[u8], n: usize) -> Option<Vec<String>> {
    let text = String::from_utf8_lossy(pdf);
    let obj = format!("\n{} 0 obj\n", 5 + (n - 1) * 2 + 1);
    let at = text.find(&obj)?;
    let body = &text[at..];
    let start = body.find("stream\n")? + "stream\n".len();
    let end = body.find("endstream")?;
    let mut lines = Vec::new();
    for part in body[start..end].split('<').skip(1) {
        let hex = part.split('>').next()?;
        let units: Vec<u16> = (0..hex.len() / 4).filter_map(|i| u16::from_str_radix(&hex[i * 4..i * 4 + 4], 16).ok()).collect();
        lines.push(String::from_utf16_lossy(&units));
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_read_back_line_by_line() {
        let mut a = Page::new(595.0, 842.0);
        a.text(40.0, 800.0, 12.0, "第一页");
        a.rect(10.0, 10.0, 5.0, 5.0);
        let mut b = Page::new(595.0, 842.0);
        b.text(40.0, 800.0, 12.0, "拍这个");
        b.text(40.0, 780.0, 12.0, "seal it");
        let pdf = write(&[a, b]);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert_eq!(page_text(&pdf, 2).unwrap(), vec!["拍这个".to_string(), "seal it".to_string()]);
        assert_eq!(page_text(&pdf, 1).unwrap(), vec!["第一页".to_string()]);
    }

    #[test]
    fn the_layout_is_pdf_1_4_with_fixed_object_numbers_one_font_and_uncompressed_streams() {
        let mut a = Page::new(595.0, 842.0);
        a.text(40.0, 800.0, 12.0, "第一页");
        let mut b = Page::new(595.0, 842.0);
        b.text(40.0, 800.0, 12.0, "seal it");
        let pdf = String::from_utf8(write(&[a, b])).unwrap();
        assert!(pdf.starts_with("%PDF-1.4\n"));
        let obj = |n: usize| -> String {
            let at = pdf.find(&format!("{n} 0 obj\n")).unwrap_or_else(|| panic!("object {n}"));
            pdf[at..].split("\nendobj\n").next().unwrap().to_string()
        };
        assert!(obj(1).contains("/Type /Catalog /Pages 2 0 R"));
        assert!(obj(2).contains("/Type /Pages /Kids [5 0 R 7 0 R] /Count 2"));
        assert!(obj(3).contains("/Subtype /Type0 /BaseFont /STSong-Light /Encoding /UniGB-UCS2-H /DescendantFonts [4 0 R]"));
        assert!(obj(4).contains("/Subtype /CIDFontType0 /BaseFont /STSong-Light") && obj(4).contains("/Registry (Adobe) /Ordering (GB1)"));
        for n in 1..=2 {
            let page = obj(5 + 2 * (n - 1));
            let content = 5 + 2 * (n - 1) + 1;
            assert!(page.contains("/Type /Page ") && page.contains(&format!("/Contents {content} 0 R")), "{page}");
            let stream = obj(content);
            assert!(stream.contains("stream\n") && !stream.contains("/Filter"), "page {n}'s content stream is plain: {stream}");
        }
        assert!(obj(6).contains(&format!("<{}> Tj", utf16_hex("第一页"))));
        assert_eq!(utf16_hex("\u{1F600}a"), "003F0061", "outside the BMP is written as ?");
    }
}
