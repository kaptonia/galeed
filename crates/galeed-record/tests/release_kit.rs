use galeed_record::recordanchor::{self, Held, Miss};

const KIT: &[u8] = include_bytes!("fixtures/galeed-0.1.3.zkit");
const PUBLISHER: &str = "0x3be672658efa08b9820bbebaf7c4f0e77433f878";
const SUMS: &str = "7a56ede89caee486d77e66bbbe9252b99676319a4434fdc76219d5b18323df91  GALEED-0.1.3-macos-arm64.dmg
c1d2ecbdc9020f029247c3559f4abd333fc9835ff39fcddfe9c6c5435bdac430  GALEED-0.1.3-macos-arm64.pkg
ab55c4b197443f2822cd5c3c12031d4e8e56784ed4bd0a55d28411b0126a2b36  galeed-desk_0.1.3_amd64.deb
730d29835ac69315f98eabec28a674c269882b975f2afac0b80a046c22c8c78e  GALEED-0.1.3-x86_64.AppImage
d92e94225a27326044db2c25c0d5881e4c89ed30f1f87aff7c48ecba8fcfd4f6  GALEED-0.1.3-windows-x86_64.zip
6fc27faef813fb26bdcedcb6e939110ab5edf73a4a5990f56927aacb1a68c13d  galeed-0.1.3-src.tar.gz
";
const OTHERS: [(&str, &str); 4] = [
    ("Galeed-CLI-0.1.3-Windows.exe", "54c75d1bb60ea363f8d82ef0a8251c1f7bd0880b7d41c61e1a5ac14fdaf910c5"),
    ("Galeed-Desk-0.1.3-Windows.exe", "5f1e72eca82b8e3bfbad605323b0e5202855ef86314c81f47f32a02873e4f467"),
    ("Galeed 0.1.3 SHA256", "88ba5c439043170d135e1ce3d6ec66ad91a26fb1bcb79c8b6eb7f6b1dc9e4c82"),
    ("Galeed 0.1.3 github repo", "25fbb5b284ebd4a212d02713a6b87c21bf20035f82d722d179609d34db8a2b8a"),
];

fn released() -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = SUMS.lines().filter_map(|l| l.split_once("  ")).map(|(d, n)| (n.to_string(), d.to_string())).collect();
    rows.extend(OTHERS.iter().map(|(n, d)| (n.to_string(), d.to_string())));
    rows
}

fn swapped(from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut out = KIT.to_vec();
    let mut i = 0;
    let mut hits = 0;
    while i + from.len() <= out.len() {
        if &out[i..i + from.len()] == from {
            out[i..i + from.len()].copy_from_slice(to);
            hits += 1;
            i += from.len();
        } else {
            i += 1;
        }
    }
    assert!(hits > 0, "{}", String::from_utf8_lossy(from));
    out
}

#[test]
fn the_published_0_1_3_record_package_names_each_of_its_ten_packages_with_the_digest_the_release_lists() {
    let kit = recordanchor::read_kit(KIT).expect("the 0.1.3 record package reads");
    let rows = released();
    assert_eq!(rows.len(), 10);
    for (name, digest) in &rows {
        let found = recordanchor::named(&kit, PUBLISHER, name, digest).unwrap_or_else(|m| panic!("{name}: {m:?}"));
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(recordanchor::name_of(&found[0]).as_deref(), Some(name.as_str()));
        assert_eq!(recordanchor::clues_for(&kit, &found, 1).len(), 1, "{name}: its anchor row names a mainnet transaction");
        assert!(recordanchor::clues_for(&kit, &found, 10).is_empty(), "{name}");
    }
}

#[test]
fn against_the_0_1_3_package_another_root_name_or_digest_is_each_said_by_its_own_word() {
    let kit = recordanchor::read_kit(KIT).expect("reads");
    let (name, digest) = &released()[0];
    let other_root = "0x5e00000000000000000000000000000000000001";
    assert_eq!(recordanchor::named(&kit, other_root, name, digest).err(), Some(Miss::OtherLedger));
    assert_eq!(recordanchor::named(&kit, PUBLISHER, "GALEED-0.1.2-macos-arm64.dmg", digest).err(), Some(Miss::NoSuchName));
    assert_eq!(recordanchor::named(&kit, PUBLISHER, name, &released()[1].1).err(), Some(Miss::OtherDigest));
}

#[test]
fn a_package_whose_header_law_or_entry_suffix_is_not_the_record_form_is_refused_by_name() {
    for (what, bent) in [
        ("header", swapped(b"zikaron-kit-file/1", b"galeedx-kit-file/1")),
        ("law", swapped(b"\"spec\":\"zikaron.kit/2\"", b"\"spec\":\"galeedx.kit/2\"")),
        ("entry suffix", swapped(b".zk1", b".gk1")),
    ] {
        match recordanchor::read_kit(&bent) {
            Err(Held::Unread { token, .. }) => assert!(token.starts_with("E_"), "{what}: {token}"),
            Err(other) => panic!("{what}: {other:?}"),
            Ok(k) => panic!("{what}: read with {} entries", k.entries.len()),
        }
    }
}
