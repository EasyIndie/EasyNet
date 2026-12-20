#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = easynet_core::profiles::fetch::resolve_subscription_url(text);
        let _ = easynet_core::profiles::parse::parse_source(text, None);
    }
});
