use super::Foo;

pub struct Bar(pub u8);

pub fn foo_inside() -> u8 {
    Foo(1).0
}
