use std::ffi::CStr;
use libloading::{Library, Symbol};

/// The trait that all HMR logic modules must implement.
pub trait HmrLogic: Send + Sync {
    fn get_message(&self) -> String;
    fn get_color(&self) -> u32;
}

/// A macro to export the HMR interface without showing C-ABI boilerplate.
#[macro_export]
macro_rules! hmr_export {
    ($t:ty) => {
        #[no_mangle]
        pub extern "C" fn _runix_hmr_get_message() -> *const i8 {
            static mut MESSAGE: Option<std::ffi::CString> = None;
            let logic = <$t>::default();
            let msg = logic.get_message();
            unsafe {
                MESSAGE = Some(std::ffi::CString::new(msg).unwrap());
                MESSAGE.as_ref().unwrap().as_ptr()
            }
        }

        #[no_mangle]
        pub extern "C" fn _runix_hmr_get_color() -> u32 {
            let logic = <$t>::default();
            logic.get_color()
        }
    };
}

pub struct HmrHost {
    lib: Library,
}

impl HmrHost {
    pub fn load(path: &str) -> Self {
        let lib = unsafe { Library::new(path).expect("Failed to load HMR library") };
        Self { lib }
    }

    pub fn get_message(&self) -> String {
        unsafe {
            let func: Symbol<unsafe extern "C" fn() -> *const i8> = 
                self.lib.get(b"_runix_hmr_get_message").expect("Symbol not found");
            let c_str = CStr::from_ptr(func());
            c_str.to_string_lossy().into_owned()
        }
    }

    pub fn get_color(&self) -> u32 {
        unsafe {
            let func: Symbol<unsafe extern "C" fn() -> u32> = 
                self.lib.get(b"_runix_hmr_get_color").expect("Symbol not found");
            func()
        }
    }
}
