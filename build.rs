// sqlx::migrate! embeds migrations/ at compile time. Cargo does not watch a directory a proc
// macro reads, so rebuild when a migration file is added, changed or removed.
fn main() {
    println!("cargo::rerun-if-changed=migrations");
}
