use crate::windows::Own;

pub const WINDOWS: Own = Own {
    product: "Galeed",
    publisher: "Kaptonia",
    folder: "Galeed",
    menu: "Galeed",
    registry: r"Software\Kaptonia\Galeed",
    upgrade: "17449308-49BC-4E33-93AD-B71525642F51",
    menu_id: "F197C5A3-1821-48AE-B914-B8B26E80E81E",
    desktop_id: "5CCD1415-FF10-4F5D-BD2B-E183DF3775AE",
    machine_path_id: "B963C540-2FED-4EC1-AEFC-701AD19599F4",
    user_path_id: "93ECBA9E-9DDD-41EB-AC99-B0608A362741",
    url: "https://github.com/kaptonia/galeed",
    stem: "GALEED",
    window_exe: "galeed-desk.exe",
    cli_exe: "galeed.exe",
    data: "galeed-desk",
    licences: LICENCES,
};

pub const LICENCES: &[&str] = &["LICENSE-NOTICE", "LICENSE", "LICENSE-CC0"];

pub struct Embedded {
    pub file: &'static str,
    pub from: &'static str,
    pub licence: &'static str,
    pub notice: &'static str,
}

pub const EMBEDDED: &[Embedded] = &[Embedded {
    file: "crates/galeed/src/bip39-english.txt",
    from: "BIP 39 English wordlist (github.com/bitcoin/bips)",
    licence: "MIT",
    notice: "crates/galeed/src/bip39-english.LICENSE.txt",
}];
