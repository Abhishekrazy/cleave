use std::fmt;

pub fn greet(name: &str) {
    println!("hello, {}!", name);
}

pub fn total() -> i32 {
    2
}

pub fn goodbye() {
    println!("bye");
}

pub fn shout(name: &str) {
    println!("{}!!!", name.to_uppercase());
}
