use dialoguer::{Select, theme::ColorfulTheme};

fn main() {
    let items = vec!["foo", "bar", "baz"];

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Make your choose!")
        .items(&items)
        .default(0)
        .max_length(7)
        .interact_opt()
        .expect("Fail to selection");

    match selection {
        Some(choose) => println!("You choose {}", items[choose]),
        None => println!("You choose none"),
    }
}
