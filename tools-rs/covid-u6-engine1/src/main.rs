fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match covid_u6_engine1::jobs::run(&args) {
        Ok(rc) => std::process::exit(rc),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
