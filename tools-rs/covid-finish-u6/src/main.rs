fn main() -> std::process::ExitCode {
    let cfg = covid_finish_u6::Config::from_env();
    std::process::ExitCode::from(covid_finish_u6::run(&cfg) as u8)
}
