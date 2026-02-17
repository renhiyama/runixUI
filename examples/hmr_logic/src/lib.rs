use runix_hmr::{HmrLogic, hmr_export};

#[derive(Default)]
pub struct MyLogic;

impl HmrLogic for MyLogic {
    fn get_message(&self) -> String {
        "THE RUST CODE IS LIVE AND CLEAN! ✨🦀".to_string()
    }

    fn get_color(&self) -> u32 {
        0xFFA500FF // Orange
    }
}

// This macro handles all the no_mangle / extern "C" / pointer stuff for you!
hmr_export!(MyLogic);
