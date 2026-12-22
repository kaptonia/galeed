use super::*;

const ME: &str = "0x00000000000000000000000000000000000000aa";
const CASE: &str = "0xcacacacacacacacacacacacacacacacacacacacacacacacacacacacacacacaca";
const VENUE: &str = "0x00000000000000000000000000000000000000b1";
const OTHER: &str = "0x00000000000000000000000000000000000000b2";

struct Floor(std::path::PathBuf);

impl Drop for Floor {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn floor(tag: &str) -> Floor {
    let d = std::env::temp_dir().join(format!("gl-governing-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Floor(d)
}

fn sha(b: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(b))
}

fn land(d: &Path, venue: &str, tag: &str, files: &[(&str, &[u8])], now: u64) -> String {
    let src = d.join(format!("src-{tag}"));
    std::fs::create_dir_all(&src).unwrap();
    let mut items = Vec::new();
    for (n, b) in files {
        std::fs::write(src.join(n), b).unwrap();
        items.push(galeed_evidence::FileItem::listed(n, b, "text/markdown").unwrap());
    }
    let subject = Value::Obj(vec![
        ("chainId".into(), Value::Int(1)),
        ("codeHash".into(), Value::Str(format!("0x{}", "c".repeat(64)))),
        ("contract".into(), Value::Str(venue.into())),
        ("id".into(), Value::Str(CASE.into())),
        ("kind".into(), Value::Str(galeed::body::KIND_EVM.into())),
    ]);
    let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject, party: ME.into(), files: items, note_md: None }).unwrap();
    std::fs::write(src.join(crate::verdict::MANIFEST_FILE), &raw).unwrap();
    let onchain = sha(&raw);
    let pack = crate::verdict::take_pack(d, ME, CASE, &onchain, &src, now);
    assert!(pack.unpacked, "{}", pack.says);
    onchain
}

const TERMS: &[u8] = b"# Terms\n\nThe standing seat rules by these terms.\n";
const CLASS: &[u8] = b"# Class 1\n\nClaims of class one.\n";

#[test]
fn a_terms_file_landed_in_the_case_is_the_standing_seats_governing_document() {
    let d = floor("one-file");
    let m = land(&d.0, VENUE, "a", &[("terms.md", TERMS), ("annex-1.pdf", b"%PDF")], 10);
    let got = of_case(&d.0, ME, VENUE, CASE, &[(0, sha(TERMS))]);
    assert_eq!(got[0].file, Some((m.clone(), "terms.md".to_string())), "victim: a judge told the terms never came while they lie in the case file");
    assert_eq!(seat_for(&got, &m, "terms.md"), Some(0));
    assert_eq!(seat_for(&got, &m, "annex-1.pdf"), None);
    assert!(received(&got, 0));
}

#[test]
fn a_terms_file_one_byte_off_is_not_received_and_the_checkout_says_so() {
    let d = floor("byte");
    let mut bent = TERMS.to_vec();
    bent[3] ^= 1;
    land(&d.0, VENUE, "a", &[("terms.md", &bent)], 10);
    let got = of_case(&d.0, ME, VENUE, CASE, &[(0, sha(TERMS))]);
    assert_eq!(got[0].file, None, "victim: a judge ruling on terms the parties never signed");
    assert!(!received(&got, 0));
}

#[test]
fn two_seats_of_one_case_each_take_their_own_document() {
    let d = floor("two-seats");
    let m = land(&d.0, VENUE, "a", &[("class-1.md", CLASS), ("terms.md", TERMS)], 10);
    let got = of_case(&d.0, ME, VENUE, CASE, &[(0, sha(TERMS)), (1, sha(CLASS))]);
    assert_eq!(got[0].file, Some((m.clone(), "terms.md".to_string())));
    assert_eq!(got[1].file, Some((m, "class-1.md".to_string())), "victim: a claim seat shown the standing terms as its own");
}

#[test]
fn a_pack_landed_later_turns_not_received_into_received() {
    let d = floor("later");
    land(&d.0, VENUE, "a", &[("payload.json", b"{}")], 10);
    assert_eq!(of_case(&d.0, ME, VENUE, CASE, &[(0, sha(TERMS))])[0].file, None);
    let m = land(&d.0, VENUE, "b", &[("terms.md", TERMS)], 20);
    assert_eq!(of_case(&d.0, ME, VENUE, CASE, &[(0, sha(TERMS))])[0].file, Some((m, "terms.md".to_string())), "victim: a judge whose terms came in a later pack and who is still told they are missing");
}

#[test]
fn a_case_number_two_venues_share_does_not_mix_their_documents() {
    let d = floor("venues");
    land(&d.0, OTHER, "a", &[("terms.md", TERMS)], 10);
    assert_eq!(of_case(&d.0, ME, VENUE, CASE, &[(0, sha(TERMS))])[0].file, None, "victim: a judge shown another venue's terms for a case of the same number");
    assert!(of_case(&d.0, ME, OTHER, CASE, &[(0, sha(TERMS))])[0].file.is_some());
}

#[test]
fn a_landed_file_whose_bytes_differ_from_its_manifest_is_not_shown() {
    let d = floor("bent");
    let m = land(&d.0, VENUE, "a", &[("terms.md", TERMS)], 10);
    assert!(matches!(open_file(&d.0, ME, CASE, &m, "terms.md"), Ok(Opened::Markdown(_))));
    let at = crate::dossier::unpacked_at(&d.0, ME, CASE, &m).unwrap().join("terms.md");
    let mut bent = TERMS.to_vec();
    bent[2] ^= 1;
    galeed_store::local::write(&at, &bent).unwrap();
    assert_eq!(open_file(&d.0, ME, CASE, &m, "terms.md"), Err(R_BENT), "victim: a judge reading terms that are not the ones the manifest names");
}
