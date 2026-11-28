//! Model downloader module (networking-gated).

#[cfg(feature = "networking")]
pub fn download_model() {}

#[cfg(not(feature = "networking"))]
pub fn download_model_disabled() {
    panic!("Networking feature is disabled. Model download is not available.");
}
