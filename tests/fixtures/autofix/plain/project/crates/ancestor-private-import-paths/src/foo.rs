use super::Bar;

pub struct Foo(pub u8);

pub fn bar_inside() -> u8 {
    Bar(2).0
}
