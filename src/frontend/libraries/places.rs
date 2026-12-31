/// Where `name` is looked for in a table made as the compiler is built (see `src/build.rs`, which has this too).
pub fn place(name: &str) -> usize {
    let mut place = 0x811c_9dc5_u32;
    for byte in name.bytes() {
        place = (place ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    (place ^ (place >> 15)) as usize
}
