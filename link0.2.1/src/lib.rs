#![no_std]
extern crate windows_x86_64_gnu;
#[macro_export]
macro_rules! link {
 ($dll:literal $abi:literal $($symbol:literal)? fn $($f:tt)*) => {
 #[link(name="windows.0.53.0")]
 extern $abi { $(#[link_name=$symbol])? pub fn $($f)*; }
 };
}
