use crate::{
    Date, Decimal, FieldWriter, IntoOption, MonthYear, RawMessage, Tag, Time, UtcTimestamp,
    WriteError,
};

/// Writes the fields of a message for a generated builder.
///
/// A value that cannot be written is not refused where it is given. The first one is kept, and
/// [`MessageBuilder::finish`] returns it.
#[derive(Debug, Default)]
pub struct MessageBuilder {
    /// The fields written so far.
    writer: FieldWriter,
    /// The first value that could not be written.
    refused: Option<WriteError>,
}

impl MessageBuilder {
    /// Creates a builder with no fields.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes a field with `value` as it is, when there is one.
    pub fn write<'a>(&mut self, tag: Tag, value: impl IntoOption<&'a [u8]>) {
        if let Some(value) = value.into_option() {
            let written = self.writer.write(tag, value);
            self.keep(written);
        }
    }

    /// Writes a field with `value` as text, when there is one.
    pub fn write_str<'a>(&mut self, tag: Tag, value: impl IntoOption<&'a str>) {
        if let Some(value) = value.into_option() {
            let written = self.writer.write_str(tag, value);
            self.keep(written);
        }
    }

    /// Writes a field with `value` as an integer, when there is one.
    pub fn write_int(&mut self, tag: Tag, value: impl IntoOption<i64>) {
        if let Some(value) = value.into_option() {
            self.writer.write_int(tag, value);
        }
    }

    /// Writes a field with `value` as an integer that is not negative, when there is one.
    pub fn write_uint(&mut self, tag: Tag, value: impl IntoOption<u64>) {
        if let Some(value) = value.into_option() {
            self.writer.write_uint(tag, value);
        }
    }

    /// Writes a field with `value` as `Y` or `N`, when there is one.
    pub fn write_bool(&mut self, tag: Tag, value: impl IntoOption<bool>) {
        if let Some(value) = value.into_option() {
            self.writer.write_bool(tag, value);
        }
    }

    /// Writes a field with `value` as a decimal, when there is one.
    pub fn write_decimal(&mut self, tag: Tag, value: impl IntoOption<Decimal>) {
        if let Some(value) = value.into_option() {
            self.writer.write_decimal(tag, value);
        }
    }

    /// Writes a field with `value` as a date, when there is one.
    pub fn write_date(&mut self, tag: Tag, value: impl IntoOption<Date>) {
        if let Some(value) = value.into_option() {
            self.writer.write_date(tag, value);
        }
    }

    /// Writes a field with `value` as a time of day, when there is one.
    pub fn write_time(&mut self, tag: Tag, value: impl IntoOption<Time>) {
        if let Some(value) = value.into_option() {
            self.writer.write_time(tag, value);
        }
    }

    /// Writes a field with `value` as a UTC timestamp, when there is one.
    pub fn write_utc_timestamp(&mut self, tag: Tag, value: impl IntoOption<UtcTimestamp>) {
        if let Some(value) = value.into_option() {
            self.writer.write_utc_timestamp(tag, value);
        }
    }

    /// Writes a field with `value` as a month and year, when there is one.
    pub fn write_month_year(&mut self, tag: Tag, value: impl IntoOption<MonthYear>) {
        if let Some(value) = value.into_option() {
            self.writer.write_month_year(tag, value);
        }
    }

    /// Writes `value` as a data field, after the field that counts its bytes, when there is one.
    pub fn write_data<'a>(&mut self, length_tag: Tag, tag: Tag, value: impl IntoOption<&'a [u8]>) {
        if let Some(value) = value.into_option() {
            let written = self.writer.write_data(length_tag, tag, value);
            self.keep(written);
        }
    }

    /// Writes a multiple-value field with `values`, when they are given, each as the text that
    /// `text` gives for it.
    ///
    /// A slice with no values is refused, as an empty value is.
    pub fn write_multiple_values<'a, T: Copy + 'a>(
        &mut self,
        tag: Tag,
        values: impl IntoOption<&'a [T]>,
        text: impl Fn(T) -> &'a str,
    ) {
        if let Some(values) = values.into_option() {
            let values = values.iter().copied().map(text);
            let written = self.writer.write_multiple_values(tag, values);
            self.keep(written);
        }
    }

    /// Returns the fields as a message, or the first value that could not be written.
    pub fn finish(self) -> Result<RawMessage, WriteError> {
        match self.refused {
            Some(refused) => Err(refused),
            None => Ok(self.writer.finish()),
        }
    }

    /// Keeps the error of `written` when it is the first.
    fn keep(&mut self, written: Result<(), WriteError>) {
        if let Err(refused) = written {
            self.refused.get_or_insert(refused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishes_with_the_fields_in_the_order_written() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.write_int(Tag(38), 100);

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "11=ORDER-1|38=100");
    }

    #[test]
    fn finishes_with_the_first_value_that_could_not_be_written() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.write_str(Tag(55), "");
        builder.write_str(Tag(1), "A\x01B");

        let refused = builder.finish().err();

        assert_eq!(refused, Some(WriteError::EmptyValue { tag: Tag(55) }));
    }

    #[test]
    fn writes_multiple_values_as_the_text_of_each() {
        let mut builder = MessageBuilder::new();
        builder.write_multiple_values(Tag(18), &[1_u8, 6], |value| match value {
            1 => "one",
            _ => "other",
        });
        builder.write_multiple_values(Tag(277), None::<&[&str]>, |value| value);

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "18=one other");
    }

    #[test]
    fn finishes_with_the_error_of_no_values() {
        let mut builder = MessageBuilder::new();
        builder.write_multiple_values(Tag(18), &[] as &[&str], |value| value);

        let refused = builder.finish().err();

        assert_eq!(refused, Some(WriteError::EmptyValue { tag: Tag(18) }));
    }

    #[test]
    fn writes_nothing_for_none() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.write_str(Tag(1), None);
        builder.write_int(Tag(38), None);
        builder.write_int(Tag(111), Some(50));

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "11=ORDER-1|111=50");
    }
}
