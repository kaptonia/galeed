use std::cell::RefCell;

thread_local! {
    static ROOM: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn no_chance(_: &mut [u8]) -> Result<(), getrandom::Error> {
    Err(getrandom::Error::UNSUPPORTED)
}

getrandom::register_custom_getrandom!(no_chance);

#[unsafe(no_mangle)]
pub extern "C" fn room(n: usize) -> *mut u8 {
    ROOM.with(|r| {
        let mut r = r.borrow_mut();
        *r = vec![0; n];
        r.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn call(command: u32) -> *const u8 {
    ROOM.with(|r| {
        let mut r = r.borrow_mut();
        let (code, out) = super::answered(command, &r);
        *r = [&code.to_le_bytes()[..], &(out.len() as u32).to_le_bytes()[..], &out[..]].concat();
        r.as_ptr()
    })
}
