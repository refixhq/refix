use bytes::Bytes;
use criterion::{Criterion, criterion_group, criterion_main};
use refix::message::{Decimal, TimePrecision, Tokenizer, UtcTimestamp};
use refix_fix44::{DIALECT, ExecutionReport, Message};
use std::hint::black_box;

fn read_typed_message(c: &mut Criterion) {
    let tokenizer = Tokenizer::new(DIALECT);
    let frame = frame(EXECUTION_REPORT);

    let expected = (
        Some("CLT0001"),
        Some(Decimal::new(1_000_000, 0)),
        Some(Decimal::new(10925, -4)),
        Some(UtcTimestamp::new(
            1_785_492_000_120_000_000,
            TimePrecision::MILLIS,
        )),
    );
    assert_eq!(read(&report(&tokenizer, frame.clone())), expected);

    c.bench_function("read_typed_message", |b| {
        b.iter(|| {
            let report = report(&tokenizer, black_box(frame.clone()));
            black_box(read(&report));
        })
    });
}

const EXECUTION_REPORT: &str = "35=8|34=123|49=BROKER|56=CLIENT|52=20260731-10:00:00.123|\
      37=ORD0001|11=CLT0001|17=EXEC0001|150=F|39=2|1=ACC001|55=EURUSD|54=1|\
      38=1000000|40=2|44=1.0925|15=USD|59=0|32=1000000|31=1.0925|30=XOFF|\
      151=0|14=1000000|6=1.0925|75=20260731|64=20260804|60=20260731-10:00:00.120|";

fn frame(body: &str) -> Bytes {
    let body = body.replace("|", "\x01");
    let mut bytes = format!("8=FIX.4.4\x019={}\x01{body}", body.len()).into_bytes();
    let checksum = bytes.iter().fold(0u8, |sum, &b| sum.wrapping_add(b));
    bytes.extend_from_slice(format!("10={checksum:03}\x01").as_bytes());

    Bytes::from(bytes)
}

fn report(tokenizer: &Tokenizer, frame: Bytes) -> ExecutionReport {
    match Message::from_raw(tokenizer.tokenize(frame).unwrap()) {
        Message::ExecutionReport(report) => report,
        other => panic!("expected an ExecutionReport, got {other}"),
    }
}

type Typed<'a> = (
    Option<&'a str>,
    Option<Decimal>,
    Option<Decimal>,
    Option<UtcTimestamp>,
);

fn read(report: &ExecutionReport) -> Typed<'_> {
    (
        report.cl_ord_id().unwrap(),
        report.order_qty_data().order_qty().unwrap(),
        report.price().unwrap(),
        report.transact_time().unwrap(),
    )
}

criterion_group!(benches, read_typed_message);
criterion_main!(benches);
