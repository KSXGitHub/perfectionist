// Every call here is written above the function it names, which pins
// that a call is recorded whether or not its callee has been seen yet.
// Each body branches on its parameter, since the rule reads a
// function's call sites only once the body decides something on it.

pub fn exercise(flag: bool, input: Option<bool>) {
    computed_bool(flag);
    computed_bool(true);
    computed_option(input);
    computed_option(None);
    literal_bool(true);
    let function = escaped;
    function(flag);
    escaped(true);
    State.computed_method(flag);
    State.computed_method(true);
}

// Not flagged: one call passes a computed value.
fn computed_bool(flag: bool) -> u32 { if flag { 1 } else { 0 } }

// Not flagged: one call passes a computed value.
fn computed_option(input: Option<bool>) -> u32 {
    match input {
        Some(_) => 1,
        None => 0,
    }
}

// Bad: its one call passes a literal.
fn literal_bool(flag: bool) -> u32 { if flag { 1 } else { 0 } }

// Not flagged: the function is also used as a value, so its callers
// cannot all be seen.
fn escaped(flag: bool) -> u32 { if flag { 1 } else { 0 } }

struct State;

impl State {
    // Not flagged: one call passes a computed value.
    fn computed_method(&self, flag: bool) -> u32 { if flag { 1 } else { 0 } }
}

pub fn literal_call_sites() {
    computed_bool(true);
    computed_option(None);
    escaped(false);
    State.computed_method(false);
}
