#[tokio::main]
async fn main() {
    if let Err(err) = barrow_road::run().await {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
