use refix_driver_threaded::Driver;
use refix_fix44::{ExecutionReport, Message};
use refix_message::{Decimal, FieldWriter, RawMessage, Tag, TimePrecision, UtcTimestamp};
use refix_session::{Event, SessionConfig};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = SessionConfig::new("FIX.4.4", "BUY", "VENUE")?.with_heartbeat_seconds(0);
    let mut driver = Driver::initiator("127.0.0.1:9876", config);

    loop {
        match driver.next_event() {
            Event::LoggedOn => driver.send("D", &new_order_single())?,
            Event::Message(message) => match Message::from_raw(message) {
                Message::ExecutionReport(report) => print_execution(&report)?,
                other => println!("ignored: {other}"),
            },
        }
    }
}

/// A NewOrderSingle (35=D) to buy 100 EUR/USD at the market.
fn new_order_single() -> RawMessage {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the system clock is set after 1970");
    let transact_time = UtcTimestamp::new(now.as_nanos() as i64, TimePrecision::MILLIS);

    let mut body = FieldWriter::new();
    body.write_str(Tag(11), "ORDER-1").expect("a valid ClOrdID");
    body.write_str(Tag(55), "EUR/USD").expect("a valid Symbol");
    body.write_str(Tag(54), "1").expect("a valid Side");
    body.write_utc_timestamp(Tag(60), transact_time);
    body.write_decimal(Tag(38), Decimal::new(100, 0));
    body.write_str(Tag(40), "1").expect("a valid OrdType");
    body.finish()
}

/// Prints what an ExecutionReport (35=8) says about the order and who took part.
fn print_execution(report: &ExecutionReport) -> Result<(), Box<dyn std::error::Error>> {
    let cl_ord_id = report.cl_ord_id()?.ok_or("the report has no ClOrdID")?;
    let status = report.ord_status()?.ok_or("the report has no OrdStatus")?;
    let filled = report.cum_qty()?.ok_or("the report has no CumQty")?;
    let price = report.avg_px()?.ok_or("the report has no AvgPx")?;
    println!("{cl_ord_id}: {status:?}, {filled} filled at {price}");

    for party in &report.party_ids()? {
        let id = party.party_id()?.ok_or("a party has no PartyID")?;
        let role = party.party_role()?.ok_or("a party has no PartyRole")?;
        println!("  {role:?}: {id}");
    }

    Ok(())
}
