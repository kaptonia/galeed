#[cfg(unix)]
#[test]
fn a_child_starting_while_the_directory_latch_goes_does_not_keep_it() {
    let d = std::env::temp_dir().join(format!("galeed-store-latch-child-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("f");
    for round in 0..200 {
        let latch = galeed_os::lock_dir(&d).unwrap().expect("起手即拿得到");
        let mut child = galeed_os::spawn(std::process::Command::new("sleep").arg("1")).unwrap();
        drop(latch);
        let before = std::fs::read(&file).ok();
        galeed_store::places::rewrite_onto(&file, Some(before.as_deref()), format!("{round}").as_bytes()).unwrap_or_else(|e| panic!("round {round}: 子进程起到一半攥着门闩:{e}"));
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = std::fs::remove_dir_all(&d);
}
