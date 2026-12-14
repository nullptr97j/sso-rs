#[macro_export]
macro_rules! sformat {
    ($($arg:tt)*) => {{
        let mut small_str = $crate::SmallString::EMPTY;
        let _ = core::fmt::write(&mut small_str, core::format_args!($($arg)*));
        small_str
    }}
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_macros() {
        assert_eq!(sformat!(":D ({})", 2), ":D (2)");
        assert_eq!(sformat!("{}", 2), "2");

        assert!(!sformat!("2").is_heap_allocated());
        assert!(!sformat!("{}", 2).is_heap_allocated());
    }
}