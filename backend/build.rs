// Migrasi tertanam di binary: bangun ulang bila isi folder berubah.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
