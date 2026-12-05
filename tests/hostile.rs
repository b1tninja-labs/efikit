//! Stubs for the ROADMAP.md rows of this group. Every test is `#[ignore]`d until its row is built; the
//! function name is the row id with dots and dashes as underscores.

#[test]
#[ignore = "hostile.noio: not built"]
fn hostile_noio() {
    todo!("hostile.noio");
}

#[test]
#[ignore = "hostile.truncate: not built"]
fn hostile_truncate() {
    todo!("hostile.truncate");
}
