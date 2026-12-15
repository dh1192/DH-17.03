//! libloading for the website's panel: a browser loads no libraries, so FreeType and
//! libjpeg-turbo's decoder are linked into the program (tools/web_panel.py compiles them of
//! their sources) and "loaded" by name from a table; every other library (HarfBuzz, FriBiDi,
//! libwebp) is not there, as on a computer without it. The app's crates stay as they are:
//! they ask libloading, and get this.

use std::ffi::OsStr;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub struct Library(fn(&[u8]) -> Option<*const ()>);

pub struct Symbol<'lib, T> {
    address: *const (),
    of: PhantomData<&'lib T>,
}

impl<T> Deref for Symbol<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: T is a function pointer (the callers ask for nothing else), which is what
        // `address` holds: a reference to the field is a reference to such a pointer
        unsafe { &*(&self.address as *const *const () as *const T) }
    }
}

/// A library that is part of the program: its functions by their names (`$absent`: those the
/// app asks of it that the website has no use for, which stop the program if called).
macro_rules! linked {
    ($table:ident: $($name:ident),* $(,)?; absent: $($absent:ident),* $(,)?) => {
        fn $table(name: &[u8]) -> Option<*const ()> {
            extern "C" {
                $(fn $name();)*
            }
            $(if name == concat!(stringify!($name), "\0").as_bytes() {
                return Some($name as *const ());
            })*
            $(if name == concat!(stringify!($absent), "\0").as_bytes() {
                return Some(absent as *const ());
            })*
            None
        }
    };
}

/// In the place of a function that was not built into the program.
extern "C" fn absent() {
    std::process::abort();
}

linked!(freetype:
    FT_Init_FreeType,
    FT_Library_Version,
    FT_New_Face,
    FT_New_Memory_Face,
    FT_Done_Face,
    FT_Request_Size,
    FT_Select_Charmap,
    FT_Get_Char_Index,
    FT_Load_Glyph,
    FT_Get_Kerning,
    FT_Get_Glyph,
    FT_Glyph_Get_CBox,
    FT_Done_Glyph,
    FT_Glyph_To_Bitmap,
    FT_Glyph_Stroke,
    FT_Glyph_StrokeBorder,
    FT_Stroker_New,
    FT_Stroker_Set,
    FT_Stroker_Done,
    FT_Bitmap_Init,
    FT_Bitmap_Convert,
    FT_Bitmap_Done,
    FT_Palette_Set_Foreground_Color;
    absent:
);

// libjpeg-turbo, the 6.2 interface: what reads a picture. Nothing on the website saves one
// (a panel that takes JPEGs is the app's to send to).
linked!(jpeg:
    jpeg_std_error,
    jpeg_CreateDecompress,
    jpeg_destroy_decompress,
    jpeg_read_header,
    jpeg_start_decompress,
    jpeg_read_scanlines,
    jpeg_finish_decompress,
    jpeg_resync_to_restart;
    absent:
    jpeg_CreateCompress,
    jpeg_destroy_compress,
    jpeg_set_defaults,
    jpeg_set_quality,
    jpeg_start_compress,
    jpeg_write_scanlines,
    jpeg_finish_compress,
);

impl Library {
    /// # Safety
    /// As libloading's: none to keep here, nothing is loaded.
    pub unsafe fn new<P: AsRef<OsStr>>(name: P) -> Result<Library, Error> {
        let name = name.as_ref().to_string_lossy();
        if name.contains("freetype") {
            Ok(Library(freetype))
        } else if name.contains("jpeg") {
            Ok(Library(jpeg))
        } else {
            Err(Error(format!("{name}: no such library in a browser")))
        }
    }

    /// # Safety
    /// T must be the type of the function `symbol` names, as with libloading.
    pub unsafe fn get<T>(&self, symbol: &[u8]) -> Result<Symbol<'_, T>, Error> {
        assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<*const ()>());
        match (self.0)(symbol) {
            Some(address) => Ok(Symbol { address, of: PhantomData }),
            None => Err(Error(format!(
                "{}: no such function",
                String::from_utf8_lossy(symbol).trim_end_matches('\0')
            ))),
        }
    }
}
