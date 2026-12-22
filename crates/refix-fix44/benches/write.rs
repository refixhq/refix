use criterion::{Criterion, criterion_group, criterion_main};
use refix::message::{
    Date, Decimal, RawMessage, SessionFields, TimePrecision, UtcTimestamp, frame,
};
use refix_fix44::{ExecType, ExecutionReport, OrdStatus, OrdType, Side, TimeInForce};
use std::error::Error;
use std::hint::black_box;

fn write_typed_message(c: &mut Criterion) {
    assert_eq!(write().unwrap().to_string(), EXECUTION_REPORT);

    c.bench_function("write_typed_message", |b| b.iter(|| black_box(write())));
}

const EXECUTION_REPORT: &str = "8=FIX.4.4|9=268|35=8|49=BROKER|56=CLIENT|34=123|\
    52=20260731-10:00:00.123|37=ORD0001|17=EXEC0001|150=F|39=2|55=EURUSD|54=1|151=0|14=1000000|\
    6=1.0925|11=CLT0001|1=ACC001|64=20260804|38=1000000|40=2|44=1.0925|15=USD|59=0|32=1000000|\
    31=1.0925|30=XOFF|75=20260731|60=20260731-10:00:00.120|10=153";

fn write() -> Result<RawMessage, Box<dyn Error>> {
    let session_fields = SessionFields {
        sender_comp_id: "BROKER",
        target_comp_id: "CLIENT",
        msg_seq_num: 123,
        sending_time: UtcTimestamp::new(1_785_492_000_123_000_000, TimePrecision::MILLIS),
        orig_sending_time: None,
        last_msg_seq_num_processed: None,
    };

    Ok(frame("FIX.4.4", &session_fields, execution_report()?)?)
}

fn execution_report() -> Result<ExecutionReport, Box<dyn Error>> {
    let price = Decimal::new(10925, -4);
    let quantity = Decimal::new(1_000_000, 0);
    let traded = UtcTimestamp::new(1_785_492_000_120_000_000, TimePrecision::MILLIS);

    let report = ExecutionReport::builder()
        .order_id("ORD0001")
        .exec_id("EXEC0001")
        .exec_type(ExecType::Trade)
        .ord_status(OrdStatus::Filled)
        .instrument(|instrument| instrument.symbol("EURUSD"))
        .side(Side::Buy)
        .leaves_qty(Decimal::new(0, 0))
        .cum_qty(quantity)
        .avg_px(price)
        .cl_ord_id("CLT0001")
        .account("ACC001")
        .settl_date(Date::new(2026, 8, 4)?)
        .order_qty_data(|order_qty_data| order_qty_data.order_qty(quantity))
        .ord_type(OrdType::Limit)
        .price(price)
        .currency("USD")
        .time_in_force(TimeInForce::Day)
        .last_qty(quantity)
        .last_px(price)
        .last_mkt("XOFF")
        .trade_date(Date::new(2026, 7, 31)?)
        .transact_time(traded)
        .build()?;
    Ok(report)
}

criterion_group!(benches, write_typed_message);
criterion_main!(benches);
