use dialoguer::Select;

fn main() {
    let items = vec!["a", "b"];
    let selection = Select::new()
        .items(&items)
        .multiple(true)
        .interact()
        .unwrap();
    println!("{:?}", selection);
}
