fn main() {
    println!("cargo:rerun-if-env-changed=LASTFM_API_KEY");
    println!("cargo:rerun-if-env-changed=LASTFM_SECRET");
    println!("cargo:rerun-if-env-changed=SPOTIFY_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=DISCORD_CLIENT_ID");
    tauri_build::build()
}
