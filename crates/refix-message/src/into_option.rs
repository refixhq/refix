use crate::Decimal;

/// A value for an optional member of a builder: the value, or an `Option` of it.
///
/// A setter that takes `impl IntoOption<T>` writes nothing when it is given `None`. Text may also
/// be borrowed from a `String` or an `Option<String>`, and a slice from a `Vec`, an `Option<Vec>`
/// or an array. A decimal may also be given as an `i64`.
pub trait IntoOption<T> {
    /// Returns the value, or `None` when there is nothing to write.
    fn into_option(self) -> Option<T>;
}

impl<T> IntoOption<T> for T {
    fn into_option(self) -> Option<T> {
        Some(self)
    }
}

impl<T> IntoOption<T> for Option<T> {
    fn into_option(self) -> Option<T> {
        self
    }
}

impl IntoOption<Decimal> for i64 {
    fn into_option(self) -> Option<Decimal> {
        Some(self.into())
    }
}

impl<'a> IntoOption<&'a str> for &'a String {
    fn into_option(self) -> Option<&'a str> {
        Some(self)
    }
}

impl<'a> IntoOption<&'a str> for &'a Option<String> {
    fn into_option(self) -> Option<&'a str> {
        self.as_deref()
    }
}

impl<'a, T> IntoOption<&'a [T]> for &'a Vec<T> {
    fn into_option(self) -> Option<&'a [T]> {
        Some(self)
    }
}

impl<'a, T> IntoOption<&'a [T]> for &'a Option<Vec<T>> {
    fn into_option(self) -> Option<&'a [T]> {
        self.as_deref()
    }
}

impl<'a, T, const N: usize> IntoOption<&'a [T]> for &'a [T; N] {
    fn into_option(self) -> Option<&'a [T]> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text<'a>(value: impl IntoOption<&'a str>) -> Option<&'a str> {
        value.into_option()
    }

    fn bytes<'a>(value: impl IntoOption<&'a [u8]>) -> Option<&'a [u8]> {
        value.into_option()
    }

    fn number(value: impl IntoOption<i64>) -> Option<i64> {
        value.into_option()
    }

    fn numbers<'a>(value: impl IntoOption<&'a [i64]>) -> Option<&'a [i64]> {
        value.into_option()
    }

    #[test]
    fn a_value_becomes_some() {
        assert_eq!(number(7), Some(7));
        assert_eq!(text("A"), Some("A"));
    }

    #[test]
    fn an_option_stays_as_it_is() {
        assert_eq!(number(Some(7)), Some(7));
        assert_eq!(number(None), None);
        assert_eq!(text(None), None);
    }

    #[test]
    fn a_decimal_is_given_as_an_integer() {
        fn decimal(value: impl IntoOption<Decimal>) -> Option<Decimal> {
            value.into_option()
        }

        assert_eq!(decimal(100), Some(Decimal::new(100, 0)));
        assert_eq!(decimal(None), None);
    }

    #[test]
    fn text_is_borrowed_from_what_owns_it() {
        let owned = "A".to_owned();
        let optional = Some("B".to_owned());

        assert_eq!(text(&owned), Some("A"));
        assert_eq!(text(&optional), Some("B"));
        assert_eq!(text(&None), None);
    }

    #[test]
    fn a_slice_is_borrowed_from_what_owns_it() {
        let owned = b"A".to_vec();
        let optional = Some(b"B".to_vec());

        assert_eq!(bytes(&owned), Some(&b"A"[..]));
        assert_eq!(bytes(&optional), Some(&b"B"[..]));
        assert_eq!(bytes(b"C"), Some(&b"C"[..]));
        assert_eq!(numbers(&vec![1, 2]), Some(&[1, 2][..]));
        assert_eq!(numbers(&[3]), Some(&[3][..]));
    }
}
