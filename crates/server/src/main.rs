#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|flag| flag == "--export") {
        let save = match args.as_slice() {
            [_, name] => barrow_road::export(name),
            _ => Err("usage: barrow-road --export NAME".into()),
        };
        match save {
            Ok(save) => println!("{save}"),
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(err) = barrow_road::run().await {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
