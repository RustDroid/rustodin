//! Printing that cannot end the program.
//!
//! `println!` panics when nobody is at the other end, as after closing the
//! terminal or in `rustodin-cli guide | head`. The program may be writing to a
//! device at that moment.

macro_rules! out {
    () => { out!("") };
    ($($text:tt)*) => { $crate::say::line(&mut std::io::stdout(), format_args!($($text)*)) };
}

macro_rules! err {
    ($($text:tt)*) => { $crate::say::line(&mut std::io::stderr(), format_args!($($text)*)) };
}

pub(crate) fn line(to: &mut impl std::io::Write, text: std::fmt::Arguments<'_>) {
    // There is nobody to tell.
    let _ = writeln!(to, "{text}");
}
