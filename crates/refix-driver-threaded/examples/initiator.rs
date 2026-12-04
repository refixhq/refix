use refix_session::SessionConfig;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = SessionConfig::new("FIX.4.4", "BUY", "VENUE")?;
    refix_driver_threaded::run("127.0.0.1:9876", config);
}
