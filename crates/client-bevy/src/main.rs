mod looks;
mod models;
mod sheet;
mod stage;
mod studio;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(plan) = sheet::sheet_plan(&args) {
        sheet::take_sheet(plan);
    }
}
