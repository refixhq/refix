use crate::{
    Date, Decimal, FieldWriter, MonthYear, RawMessage, Tag, Time, UtcTimestamp, WriteError,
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

    /// Writes a field with `value` as it is.
    pub fn write(&mut self, tag: Tag, value: &[u8]) {
        let written = self.writer.write(tag, value);
        self.keep(written);
    }

    /// Writes a field with `value` as text.
    pub fn write_str(&mut self, tag: Tag, value: &str) {
        let written = self.writer.write_str(tag, value);
        self.keep(written);
    }

    /// Writes a field with `value` as an integer.
    pub fn write_int(&mut self, tag: Tag, value: i64) {
        self.writer.write_int(tag, value);
    }

    /// Writes a field with `value` as an integer that is not negative.
    pub fn write_uint(&mut self, tag: Tag, value: u64) {
        self.writer.write_uint(tag, value);
    }

    /// Writes a field with `value` as `Y` or `N`.
    pub fn write_bool(&mut self, tag: Tag, value: bool) {
        self.writer.write_bool(tag, value);
    }

    /// Writes a field with `value` as a decimal.
    pub fn write_decimal(&mut self, tag: Tag, value: Decimal) {
        self.writer.write_decimal(tag, value);
    }

    /// Writes a field with `value` as a date.
    pub fn write_date(&mut self, tag: Tag, value: Date) {
        self.writer.write_date(tag, value);
    }

    /// Writes a field with `value` as a time of day.
    pub fn write_time(&mut self, tag: Tag, value: Time) {
        self.writer.write_time(tag, value);
    }

    /// Writes a field with `value` as a UTC timestamp.
    pub fn write_utc_timestamp(&mut self, tag: Tag, value: UtcTimestamp) {
        self.writer.write_utc_timestamp(tag, value);
    }

    /// Writes a field with `value` as a month and year.
    pub fn write_month_year(&mut self, tag: Tag, value: MonthYear) {
        self.writer.write_month_year(tag, value);
    }

    /// Writes `value` as a data field, after the field that counts its bytes.
    pub fn write_data(&mut self, length_tag: Tag, tag: Tag, value: &[u8]) {
        let written = self.writer.write_data(length_tag, tag, value);
        self.keep(written);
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
}
