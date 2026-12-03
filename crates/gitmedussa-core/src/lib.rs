//! gitMedussa core. It has no UI dependency; the Git engine and the commit graph will live here.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_name_is_spelled_with_a_double_s() {
        assert_eq!(PRODUCT_NAME, "gitMedussa");
    }

    #[test]
    fn version_is_the_package_version() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(!VERSION.is_empty());
    }
}
