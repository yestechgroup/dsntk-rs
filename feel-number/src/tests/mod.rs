#[cfg(not(any(feature = "pure-rust", target_arch = "wasm32")))]
mod differential;
mod oracle;
