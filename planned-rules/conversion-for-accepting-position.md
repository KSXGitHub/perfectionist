# `conversion_for_accepting_position`

**Source:** this repository's own review history.
<https://github.com/KSXGitHub/perfectionist/pull/586#discussion_r4430603983>
asked, of a suggestion that had just been rewritten from
`os_str.to_str() == Some("x")` to `os_str == OsStr::new("x")`:

> If one write the following lines:
>
> ```rust
> let a = os_str == OsStr::new("x");
> let b = os_str == "x".as_ref();
> let c = os_str == OsStr::new(str_slice);
> let d = os_str == str_slice.as_ref();
> let c = os_str == path.as_os_str();
> let d = os_str == path.as_ref();
> ```
>
> Would any of the lines trigger any rustc or Clippy lint?
>
> Since, y'know, the intermediary steps are redundant.

The reply in
<https://github.com/KSXGitHub/perfectionist/pull/586#discussion_r4430611410>
established that nothing fires: every rustc lint and the whole of
`clippy::all`, `pedantic`, `nursery`, `cargo` and `restriction` left
the comparisons alone, and the nearest lint,
`clippy::cmp_owned`, fires on the **allocation** rather than on the
redundancy. `OsStr::new` allocates nothing, so there is nothing for
it to object to.

That gap is this rule.

## Status

The comparison position ships, so the rest of this file is the spec
for what does not.

Implemented, in `src/rules/conversion_for_accepting_position.rs`:

- The comparison position over every operator, with the conversion set
  in [(a)](#a-the-conversion).
- The conditions in
  [(c)](#c-the-position-has-to-accept-the-operand-unconverted),
  [(d)](#d-the-conversion-carries-nothing-else) and
  [(e)](#e-the-rewrite-must-select-an-impl-that-agrees), and every
  exemption the [Exemptions](#exemptions) list names.
- `include_path_comparisons`, with the version gate
  [Configuration](#configuration) asks for.
- The suggestion as `Applicability::MachineApplicable`, per
  [The fix can orphan an import](#the-fix-can-orphan-an-import).

Not implemented:

- **The argument position.** [Difficulty](#difficulty) rates it Hard
  and records that it finds nothing in this repository, so it ships
  separately rather than holding the comparison position back. The
  spec for it is [(b)](#b-the-position) and the argument half of
  [(c)](#c-the-position-has-to-accept-the-operand-unconverted).

One divergence from what this file proposed. The agreement check in
[(e)](#e-the-rewrite-must-select-an-impl-that-agrees) is described
here as a set of pairings of a source type with a target type, and
that shape is not sufficient: a pairing's answer also depends on the
*other* operand. `path == Path::new(lit)` pairs a `&str` source with a
`&Path` target and agrees, because the other operand is a path and
makes both spellings compare components, where the same pairing in
`os_str == Path::new(lit)` would not. The implementation sorts each
operand type into the family it compares in, bytewise or
componentwise, and asks whether the pair of families decides the same
way before and after the rewrite.

## Statement

A value is converted so that it will fit the position it is about to
stand in, and that position already accepted it unconverted. The
conversion changes the type, satisfies nothing that was not already
satisfied, and the reader has to work out which of those two it was
doing.

The shape review asked about:

**Avoid.** The literal is wrapped in the type of the thing it is
compared against:

```rust
os_str == OsStr::new("x")
```

**Prefer.** `OsStr` has compared equal to `str` since Rust 1.0.0, so
the wrapper satisfies nothing the comparison had not already:

```rust
os_str == "x"
```

The same redundancy turns up in places other than a comparison.

**Avoid.** A parameter bounded by `AsRef<Path>` accepts a `&str`, so
wrapping the argument in `Path::new` hands the callee something it
would have built itself:

```rust
File::open(Path::new("config.toml"))
```

**Prefer:**

```rust
File::open("config.toml")
```

What the comparison and the call have in common is not the operator
and not the type. It is that the position had already said what it
accepts, and the author converted anyway.

## Why restrict this?

This is a stylistic preference, not a correctness issue. For every
form the rule fires on, the two spellings compute the same answer on
every input, which
[The rewrite is an identity](#the-rewrite-is-an-identity) establishes
family by family. The objection is to what the reader has to carry:

- **A type named for no reason.** `OsStr::new("x")` names an `OsStr`.
  The comparison names one already, by having an `OsStr` as its other
  operand. The second naming is not a second fact.
- **A question the reader has to answer to rule the conversion out.**
  A conversion inside a comparison sometimes cannot be dropped
  without changing what the comparison does, and
  [(e)](#e-the-rewrite-must-select-an-impl-that-agrees) records the
  cases among these same types where that is so. So a reader who
  meets one cannot skip it: they have to decide whether it changes
  which `PartialEq` impl is selected. Where the answer is no, they
  made that decision and learned nothing from it.
- **A claim about reachability that was never true.** The wrapper
  reads as "this would not compile without me". For the OS-string
  family that has been false since Rust 1.0.0, which is the whole
  life of the stable language.

### Cost is not the argument

The conversions this rule reports are free. `OsStr::new` is a
reborrow, `Path::new` is a reborrow, and `as_str` / `as_slice` /
`as_os_str` / `as_path` hand back a view of storage that already
exists. Removing one saves no allocation and no work, and the rule
does not claim otherwise.

That is deliberate, and it is what separates this rule from the
lints that already cover some of these conversions.
`clippy::cmp_owned` and `clippy::unnecessary_to_owned` fire on the
*allocating* conversions in these same positions, and they fire
because of the allocation;
[Interaction with Clippy and rustc](#interaction-with-clippy-and-rustc)
lists which conversions each one recognises and which it ignores.
A rule motivated by cost would be a worse version of those two. A
rule motivated by wording reaches the ones they decline, and reaches
them for a reason that needs no benchmark.

### The rewrite is an identity

Each family this rule covers was checked on this host, by compiling
both spellings and comparing their answers rather than by reading the
impls.

**The OS-string family.** `impl PartialEq<str> for OsStr` and
`impl PartialEq<str> for OsString` are both `#[stable(feature =
"rust1", since = "1.0.0")]`, and both compare the encoded bytes. The
one level std added later is `impl PartialEq<&str> for OsString`,
which is `#[stable(feature = "os_str_str_ref_eq", since = "1.29.0")]`
and is what an owned `OsString` compared against a literal needs.
`os_str == lit` agreed with `os_str == OsStr::new(lit)` on every
input tried: each of the 256 byte values as a one-byte OS string
against literals including the empty one and several holding `/`,
and every two-byte pair against a literal derived from its first
byte. `OsStr` also has `PartialOrd<str>`, so the ordering operators
belong to this family too.

**The byte-buffer and text families.** `Vec<u8>` compares against a
byte-string literal and `String` against a string literal, so
`v.as_slice() == b"xy"` and `s.as_str() == "x"` each drop their view.
`v == lit` agreed with `v.as_slice() == lit` over every one-byte and
two-byte buffer, against literals including the empty one and two
that are not valid UTF-8. `s == lit` agreed with `s.as_str() == lit`
over every `char` below U+2000, against literals including `é` and
U+FFFD, and a `Cow<'_, str>` and a `Box<str>` agreed over those same
inputs. The owned side may also be the right-hand operand, which is
how this repository writes it, and `left == owned` agreed with
`left == owned.as_str()` over those inputs too.

**The path family is the exception, and it is exempt by default.**
`impl PartialEq<str> for Path` exists, so `path == "a/b"` compiles.
It is `#[stable(feature = "eq_str_for_path", since = "1.91.0")]`, and
it does **not** compare the string. It compares components:
`Path::new("a/b") == "a//b"` is `true`, where `"a/b" == "a//b"` is
`false`. The rewrite is still an identity. `path == lit` agreed with
`path == Path::new(lit)` and with `path == OsStr::new(lit)` on every
pair drawn from a set of shapes including `//`, `a/b/`, `./a`,
`a/./b` and `a/../b`, so the rule could fire here and be correct.
[Configuration](#configuration) says why it does not.

## What to lint

Fire on **(a)** a conversion standing in **(b)** a position that
**(c)** accepts the conversion's own operand unconverted, where
**(d)** the conversion carries nothing else and **(e)** the impl the
rewrite selects agrees with the impl it replaces.

### (a) The conversion

The conversion is one of these, recognised by what it does rather
than by where it sits:

- **A borrowing constructor** whose argument is the converted value:
  `OsStr::new(v)`, `Path::new(v)`. Both take `&S` for
  `S: AsRef<OsStr> + ?Sized`, the one returning `&Path` included, and
  hand back a reborrow.
- **A view method** taking `&self` and handing back a borrow of the
  receiver's own storage: `as_str`, `as_slice`, `as_os_str`,
  `as_path`, `as_bytes`, `as_encoded_bytes`, `as_ref`, `deref`.

The allocating conversions are **not** in the set.
`PathBuf::from(v)`, `v.to_owned()`, `v.to_vec()`, `v.to_path_buf()`
and the rest belong to the lints named in
[Interaction with Clippy and rustc](#interaction-with-clippy-and-rustc),
and the fidelity-destroying UTF-8 ones belong to
`perfectionist::needless_utf8_conversion`. Keeping them out is what
makes [The rewrite is an identity](#the-rewrite-is-an-identity) a
statement about the whole trigger rather than about most of it.

### (b) The position

- **A comparison operand.** `==`, `!=`, `<`, `<=`, `>`, `>=`. Either
  operand may hold the conversion.
- **A call or method argument** whose parameter is generic with a
  single trait bound.

Deliberately not positions, each for a reason worth recording:

- **A `let` with a type annotation.** `let s: &str = string.as_str()`
  could drop its view, because `&string` coerces. The rule declines
  it: an annotation is where a reader goes *looking* for the type, so
  a conversion that names the same type is answering the question the
  annotation asked rather than restating one the reader already had.
  `clippy::explicit_deref_methods` reaches the `deref()` spelling of
  this position and no other spelling of it, which is the same
  judgement drawn narrowly.
- **A `return` or tail expression.** No coercion runs from `&str` to
  `&Path`, so wherever the return type differs from the operand's
  type, dropping the conversion stops the function compiling.
  Checked: `fn f(s: &str) -> &Path { s }` is `E0308`.
- **A struct-literal field.** The field's type is concrete, and
  nothing coerces into it, so a conversion that reaches it is the
  only reason the field type-checks.

### (c) The position has to accept the operand unconverted

Asked of the compiler rather than of a table, so a user type reaches
the rule on the same terms as a std one.

For a comparison, the question is whether the operator's own trait is
implemented between the two operand types **as written**, which means
at the reference depth they are written at. That depth decides it,
and std does not supply every level:

| Written            | Compiles |
|--------------------|----------|
| `&PathBuf == &str` | yes      |
| `PathBuf == &str`  | no       |
| `OsString == &str` | yes      |

`&PathBuf == &str` reaches the blanket
`impl PartialEq<&B> for &A where A: PartialEq<B>`, which holds here
because `PathBuf: PartialEq<str>` does. An owned `PathBuf` on the
left reaches no blanket impl at all, so that spelling asks for
`PartialEq<&str> for PathBuf`, and std supplies only
`PartialEq<str>`. For `OsString` it supplies both, which is what
`OsString == &str` compiles on.

So a rule that strips the conversion and asks about the base types
reports a rewrite that does not build. It has to ask about the types
the operands have.

`PartialEq` holding is also no evidence that `PartialOrd` does, and
the two shortfalls do not even report alike. `OsStr` has both against
`str`. `Path` has only `PartialEq`, so `PartialOrd::lt` on a `&Path`
and a `&str` is `E0277`, "can't compare `Path` with `str`". `String`
has only `PartialEq`, and there the same call is `E0308`, because
`String`'s only `PartialOrd` is against itself and `&str` will not
unify with it. So each operator has to be checked against its own
trait, and a rule reading the error text rather than the trait would
miss one of the two.

For an argument, the question is whether the operand's type satisfies
the parameter's bound. `perfectionist::folded_command_setter` already
asks a question of this shape, and
[`src/rules/folded_command_setter/setter.rs`](../src/rules/folded_command_setter/setter.rs)
records the trap found while building it: a bound satisfied through a
reference is not the same bound. Reuse that reasoning rather than
rediscovering it.

### (d) The conversion carries nothing else

A conversion can be doing a second job. Each job here was found by
compiling the rewrite rather than by reasoning about it:

- **It pins a type parameter two arguments share.** For
  `fn pair<P: AsRef<Path>>(a: P, b: P)`, the call
  `pair(Path::new("x"), p)` compiles and `pair("x", p)` is `E0308`,
  because `P` cannot be both.
- **It meets a turbofish.** `one::<PathBuf>("x")` is `E0308` where
  `one(PathBuf::from("x"))` compiles.
- **It decides which impl a second bound uses.** A parameter bounded
  `AsRef<[u8]> + Debug` prints `[120, 121]` for `s.as_bytes()` and
  `"xy"` for `s`. `Hash` diverges the same way: on this host,
  hashing `"xy"`, `b"xy"` as a slice and `Path::new("xy")` gave a
  different value for each. So the single-bound
  condition in [(b)](#b-the-position) is not conservatism. A second
  bound makes the source type observable, and the rewrite stops being
  an identity.
- **It builds the type an enclosing wrapper fixes.** `Option` derives
  its `PartialEq` between two of the same type, so
  `p.file_name() == Some(OsStr::new("x"))` compiles and
  `p.file_name() == Some("x")` is `E0308`. A conversion under `Some`,
  `Ok` or any other constructor is reached through that constructor's
  own type, not through the comparison, and is out of the trigger.

### (e) The rewrite must select an impl that agrees

This is the condition that cannot be delegated to the type system,
and the OS-string-against-path case is the proof.

`os_str == path.as_os_str()` compares **bytes**: both operands are
`OsStr`, so `<OsStr as PartialEq>::eq` runs. Drop the view and
`os_str == path` still compiles, because `impl PartialEq<Path> for
OsStr` exists. It is one of the pair generated by std's
`impl_cmp_os_str!`, stable since 1.8.0, whose body is
`<Path as PartialEq>::eq(self.as_ref(), other)`, so it compares
**components**. Checked on this host: `OsStr::new("a/b") ==
Path::new("a//b")` is `true`, and `OsStr::new("a/b") ==
Path::new("a//b").as_os_str()` is `false`.

So that `.as_os_str()` is what holds the comparison to bytes.
Dropping it still compiles, and the answer changes. A rule that fires
on it is wrong, and no amount of trait querying tells it so, because
both spellings type-check and the traits are the same trait.

The consequence for the design: **candidacy is type-driven,
equivalence is not.** The rule carries a closed set of conversions
whose equivalence has been checked at the pairing of source type and
target type, and fires only inside it. That set is not configurable,
per [Configuration](#configuration).

One narrower form of the same hazard: in a comparison where **both**
operands carry a droppable conversion, dropping either is valid and
dropping both need not be. `p.as_path() == Path::new("x")` admits
`p == Path::new("x")` and admits `p.as_path() == "x"`, and `p == "x"`
is `E0277` for an owned `PathBuf`. So the rule reports at most one
operand of a comparison.

### Exemptions

- A conversion the position needs, per
  [(c)](#c-the-position-has-to-accept-the-operand-unconverted).
- A conversion doing a second job, per
  [(d)](#d-the-conversion-carries-nothing-else).
- A conversion whose removal would change the answer, per
  [(e)](#e-the-rewrite-must-select-an-impl-that-agrees).
- A conversion inside the body of the very `PartialEq` or
  `PartialOrd` impl whose rewrite would dispatch back to it. std is
  full of these: `impl PartialEq for str` is
  `self.as_bytes() == other.as_bytes()`, and
  `impl PartialEq<PathBuf> for str` is `self == other.as_path()`.
  Dropping either view spells the impl in terms of itself. rustc's
  `unconditional_recursion` does catch the result, so the mistake is
  reported rather than silent. That is a reason to exempt the
  position rather than to accept it: a suggestion that trades this
  rule's warning for a rustc one has not improved the code.
- A conversion of a path compared against a literal, unless
  `include_path_comparisons` is set, per
  [Configuration](#configuration).
- Proc-macro-synthesised nodes, per
  [Implementation notes](#implementation-notes).

## Examples

### A comparison operand

The examples that name a file are shapes this repository held before
`conversion_for_accepting_position` reported them; each of those
files now spells the comparison the preferred way.

**Avoid.** The anchor search in
[`src/cargo_target.rs`](../src/cargo_target.rs) wrapped a literal,
where `name` is already an `&OsStr`:

```rust
components.iter().rposition(|name| *name == OsStr::new("src"))
```

**Prefer.** The other operand is what names the `OsStr`, so the
literal can stand alone:

```rust
components.iter().rposition(|name| *name == "src")
```

**Avoid.** The temp-directory check in
[`utils/src/temp_dir.rs`](../utils/src/temp_dir.rs) wrapped a `&str`
constant:

```rust
temp_dir.file_name().filter(|name| *name == OsStr::new(CHOSEN_NAME))
```

**Prefer:**

```rust
temp_dir.file_name().filter(|name| *name == CHOSEN_NAME)
```

**Avoid.** A `&String` compared against a `&str`, where
[`src/macro_path.rs`](../src/macro_path.rs) took a view of the
owned side:

```rust
segment.ident.name.as_str() == entry_segment.as_str()
```

**Prefer.** `str` compares against `String`, so the owned side needs
no view. The same function already spells it this way where the
entry is reached by index:

```rust
segment.ident.name.as_str() == entry_segment
```

**Avoid.** A view taken of an owned buffer that the comparison would
have taken itself:

```rust
bytes.as_slice() == b"magic"
```

**Prefer:**

```rust
bytes == b"magic"
```

### An argument

**Avoid.** The parameter is bounded `AsRef<Path>`, so it accepts the
literal:

```rust
fs::read_to_string(Path::new("config.toml"))
```

**Prefer:**

```rust
fs::read_to_string("config.toml")
```

**Avoid.** A view handed to a bound that would have taken the same
view:

```rust
command.arg(path.as_os_str())
```

**Prefer.** `Command::arg` takes `impl AsRef<OsStr>`, and
`<&Path as AsRef<OsStr>>::as_ref` is `as_os_str`:

```rust
command.arg(path)
```

### Not flagged

```rust
// Not flagged: the comparison is against a `Path`, whose equality
// compares components rather than bytes, and dropping the wrapper
// would leave that spelled like a string comparison. Set
// `include_path_comparisons` to opt in.
root == Path::new("")

// Not flagged: `Option` compares two of the same type, so the
// wrapper is what makes the operands meet at all.
root.file_name() == Some(OsStr::new("main.rs"))

// Not flagged: both operands are `OsStr` here, so the comparison is
// bytewise. Dropping the view would compare an `OsStr` against a
// `Path`, which std implements by comparing components, so the
// answer would change.
os_str == path.as_os_str()

// Not flagged: an owned `PathBuf` has no `PartialEq<&str>`, so the
// literal cannot stand alone on the right of this comparison.
path_buf == Path::new("x")

// Not flagged: `read_workspace_from` takes a concrete `&Path`, and
// a `&String` does not coerce to one.
read_workspace_from(Path::new(&manifest_dir))

// Not flagged: both arguments instantiate one type parameter, and
// the wrapper is what fixes it.
pair(Path::new("x"), other_path)

// Not flagged: this is the body of `impl PartialEq for str`, so
// dropping the views would define the impl in terms of itself.
self.as_bytes() == other.as_bytes()
```

## Suggested fix

Replace the conversion expression with its operand, and say which
operand in the help text so a reader can see the comparison the fix
leaves behind:

> **warning:** `OsStr::new` converts a value this comparison already
> accepts
>
> **help:** compare against `"src"` directly

### The fix can orphan an import

Measured, by applying the two OS-string fixes and type-checking the
workspace: the
[`utils/src/temp_dir.rs`](../utils/src/temp_dir.rs) fix leaves
`use std::ffi::OsStr;` with no remaining use, which is an
`unused_imports` warning and a build failure under this project's
`-D warnings`. The
[`src/cargo_target.rs`](../src/cargo_target.rs) fix does not, because
that module names `OsStr` elsewhere.

This file first read that as a reason to emit
`Applicability::MaybeIncorrect` until the removed path could be proven
unused. The suggestion ships as `Applicability::MachineApplicable`
instead, on two grounds.

**The variant asks about meaning, not about what warns next.** rustc
documents `MachineApplicable` as a suggestion that "maintains the exact
meaning of the code", and `MaybeIncorrect` as one that "may be what the
user intended, but it is uncertain". The rule reports only where the
rewrite answers as the original did, which is the former. Neither the
Clippy book nor the rustc dev guide makes a suggestion that leaves a
warning behind a reason to downgrade.

**`unused_imports` carries its own fix.** That suggestion is
machine-applicable, so `cargo fix` and `cargo clippy --fix` delete the
orphaned import. Checked by planting a file whose `use std::ffi::OsStr;`
has no remaining use and running a fix pass over it: the import is gone
afterwards. `tests/fixtures/autofix` drives each project through rounds
of exactly that shape, a perfectionist fix followed by a Clippy fix,
which is where the leftover is settled rather than in this rule.

The `-D warnings` that turns the leftover into a build failure is this
project's own lint configuration rather than a property of the
suggestion.

## Configuration

```toml
["perfectionist::conversion_for_accepting_position"]
# Also report a path compared against a string literal. Off by
# default, because dropping the wrapper leaves a componentwise
# comparison spelled like a bytewise one.
include_path_comparisons = false
```

The path family is the one case where the wrapper does something the
rule cannot measure. `path == Path::new("a/b")` and `path == "a/b"`
give the same answer on every input, and only the wrapped spelling
warns the reader that the answer is componentwise: that `"a/b"` will
match a stored `"a//b"`. So the wrapper does no type work and does
tell the reader something, and which of those matters more is a
judgement each project should make rather than take from a default.

Keeping the family off by default also puts the rule's MSRV question
behind the knob. `impl PartialEq<str> for Path` is stable
since 1.91.0, so a project with an older `rust-version` cannot take
this fix; a project that sets `include_path_comparisons` needs the
suggestion gated on `clippy_utils::msrvs::Msrv`, which
[`src/rules/map_or.rs`](../src/rules/map_or.rs) already reads from
`Cargo.toml` for the same purpose. Nothing in the default trigger
is newer than `impl PartialEq<&str> for OsString`, stable since
1.29.0, which is below any `rust-version` a project is likely to be
holding.

No knob extends the conversion set. The rule's claim is that the
rewrite is an identity, and
[(e)](#e-the-rewrite-must-select-an-impl-that-agrees) shows that
claim resting on checked pairings rather than on anything the type
system reports. An `extra_conversions` list would let a project
assert an equivalence the rule cannot verify. That is not a knob but
a way of turning the rule into a guess.

## Default state

Active by default, for the comparison position over the conversions
in [(a)](#a-the-conversion).

The conditions are exclusions rather than heuristics: each asks the
compiler a question with a yes-or-no answer, and
[(e)](#e-the-rewrite-must-select-an-impl-that-agrees), which cannot
be asked of the compiler, is answered by the closed conversion set
rather than by inference. A site that passes all of them has a
rewrite that compiles and agrees, which the sites found in this
repository were checked to have.

The argument position ships in the same state once it is built. The
single-bound condition holds it to an identity, so its risk is no
higher than the comparison position's. It finds nothing in this
repository, which [Difficulty](#difficulty) accounts for.

## Implementation notes

These notes record what is certain about the rule's *shape*. The
`rustc` / `clippy_utils` calls these notes name are ones this
repository already uses; the rest are left to the implementer to
choose and verify, since none of them has been compiled against
here.

- **`LateLintPass`, not `EarlyLintPass`.** Every condition is a
  question about types, so `typeck_results` and `implements_trait`
  are the whole mechanism. An early pass can see the call and nothing
  that decides it.
- **Triggers are HIR expression shapes, not source text.** A
  comparison is a `Binary`, a conversion is a `Call` or a
  `MethodCall`, so the parser-combinator convention in
  [`IMPLEMENTATION_CONVENTIONS.md`](./IMPLEMENTATION_CONVENTIONS.md)
  does not apply. The one piece of text handling is lifting the
  operand's snippet into the help text.
- **The conversion set is this rule's own, and overlaps neither
  sibling's.**
  The UTF-8 conversions that
  `perfectionist::needless_utf8_conversion` and
  `perfectionist::utf8_conversion_for_literal_comparison` share are
  excluded here by [(a)](#a-the-conversion), so there is no list to
  factor out. The module that pair shares,
  [`src/utf8_conversion.rs`](../src/utf8_conversion.rs), does not
  serve this rule either: it names the non-UTF-8 native form a
  decoded value came from, and answers `None` for `str`, `String`
  and `Cow<'_, str>`, which this rule has to sort into the family
  they compare in.
- **The operand types come from the expression, not from the
  conversion's signature.** The reference-depth table in
  [(c)](#c-the-position-has-to-accept-the-operand-unconverted) is the
  reason: `expr_ty` on each operand, and `implements_trait` for the
  operator's trait against those types, is the check. Peeling
  references before asking turns a reported rewrite into one that
  does not build.
- **Proc-macro suppression.** The natural diagnostic span is the
  conversion sub-expression, which is narrower than the enclosing
  comparison. That is the case the
  [proc-macro suppression convention](./IMPLEMENTATION_CONVENTIONS.md#suppressing-proc-macro-synthesised-violations)
  identifies as uncovered by `report_in_external_macro: false`. Apply
  the late-pass `crate::common::hir_in_external_macro` guard it
  prescribes, and add a
  `ui/conversion_for_accepting_position_proc_macro.rs` fixture only
  if a non-vacuous one can be built: delete the guard and confirm the
  fixture turns red. Otherwise record at the span-selection site why
  it is omitted.
- **A fixture is owed to each exemption that compiles.** The
  exemptions that fail to compile are held by the build; the ones
  that compile and change the answer are held by nothing but a test.
  `os_str == path.as_os_str()`, the `Some`-wrapped wrapper, and the
  `impl PartialEq` body each need a `ui/` case, and each is only real
  if removing the exemption that covers it turns the case red.

### Difficulty

**Medium** for the comparison position, which is the core and the
tier this repository's own sites were in: a `Binary` whose operand
is a recognised conversion, two `expr_ty` queries, one
`implements_trait` per candidate operator, a lookup in the closed
conversion set, and the exemptions in
[(d)](#d-the-conversion-carries-nothing-else).

**Hard** for the argument position, and the difficulty is not the
bound check. It is everything around it: walking `predicates_of` to
establish that the parameter has exactly one bound, recognising a
turbofish, and recognising a type parameter that another argument
also fixes.
[`src/rules/folded_command_setter/setter.rs`](../src/rules/folded_command_setter/setter.rs)
already solves the nearest version of this and is worth reading
before starting, because the `&Key: AsRef<OsStr>` trap it records is
the same trap in a different position.

How much the tier would find is also worth knowing before planning
the work. Scanning this repository found no instance: every
path-taking and OS-string-taking parameter here is a concrete
`&Path` or `&OsStr`, which no literal coerces to, so dropping the
wrapper at any of those call sites would stop the call compiling.
The tier is in the design because the redundancy is real where the
generic bound is, not because this repository is waiting on it.

**Deferrable**, and not in the design:

- The `let`-with-annotation position, per
  [(b)](#b-the-position).
- A conversion bound to a local before the position that consumes it.
  Establishing that the binding reaches only accepting positions is
  the local-dataflow problem, and the same deferral is recorded in
  [`utf8-conversion-for-literal-comparison.md`](./utf8-conversion-for-literal-comparison.md)
  for the same reason.
- Promoting the fix to machine-applicable, which needs the
  orphaned-import question in
  [The fix can orphan an import](#the-fix-can-orphan-an-import)
  answered.

## Interaction with Clippy and rustc

**Neither has a lint for this.** Checked against
`clippy 0.1.98 (14cae68132 2026-07-08)` by running the shapes in
[Examples](#examples) under `clippy::all`, `clippy::pedantic`,
`clippy::nursery`, `clippy::cargo` and `clippy::restriction`
together. Nothing fired on any conversion this rule reports. The only
diagnostics were about the probes' own unrelated style
(`clippy::needless_pass_by_value`, `clippy::ptr_arg`,
`clippy::inline_trait_bounds` and others of that kind).

The lints that come closest, each confirmed by running it:

- **`clippy::cmp_owned`** flags an owned value created for a
  comparison. It recognises `String::from`, `to_owned`, `to_string`,
  `OsString::from`, `PathBuf::from` and `Vec::from`, and suggests the
  bare literal for each. It fires on none of this rule's
  conversions, and it also leaves `to_vec`, `to_path_buf`,
  `to_os_string` and `clone` alone in the same position. Those
  allocate, so [(a)](#a-the-conversion) excludes them here, and
  `cmp_owned` does not reach them: between the two rules they are
  reported by neither.
- **`clippy::unnecessary_to_owned`** is the argument-position
  counterpart, and sorts the same way: it fires on
  `generic_str(s.to_string())` and on `command.arg(s.to_string())`,
  and not on `generic_osstr(OsStr::new(s))` or
  `generic_path(PathBuf::from("x"))`.
- **`clippy::useless_conversion`** flags `Into::into` and
  `From::from` where the type before and after are **the same**. It
  fires on `String::from(s)` for an owned `String` and not on
  `v == OsStr::new("x")`. So this rule is a widening of it rather
  than a refinement, which is why
  [the name-mirroring convention](./IMPLEMENTATION_CONVENTIONS.md#mirror-the-clippy-name-only-for-a-genuine-refinement)
  forbids borrowing its name: a reader who transferred their
  knowledge of `useless_conversion` would expect the type before the
  conversion and the type after it to be the same, where this rule's
  interest begins once they differ.
- **`clippy::useless_asref`** flags `as_ref` where the type is
  unchanged, which is the identity case again rather than this one.
- **`clippy::explicit_deref_methods`** flags `.deref()` and suggests
  `&*`. It reaches the `let`-annotation position for that one method
  name, and [(b)](#b-the-position) declines that position for every
  method name, `deref` included.
- **`clippy::op_ref`** flags a reference taken of an operand. It
  fires on `v == &OsString::from("x")` and objects to the `&`, not to
  the conversion under it.
- **`unconditional_recursion`**, a rustc built-in, catches the
  mistake the `impl PartialEq` exemption exists to avoid, which makes
  that exemption about not emitting a bad suggestion rather than
  about safety.

## Interaction with sibling rules

- **`perfectionist::needless_utf8_conversion`** reaches the same
  argument position with a different conversion set and a different
  rationale. Its set is the conversions that **lose fidelity**:
  `to_string_lossy()`, `display().to_string()` and the
  `unwrap`-on-`None` forms. Its rewrite is a correction, because a
  corrupted path reaching the OS names the wrong file, and its
  heading is "Why is this bad?" for that reason.

  This rule's set is the conversions that are **free and faithful**,
  and its rewrite is an identity, which is what makes its heading
  "Why restrict this?". The two sets are disjoint by
  [(a)](#a-the-conversion), and disjoint in the direction that
  matters: a conversion whose removal changes the answer is outside
  this rule by construction, and changing the answer is exactly what
  the other rule is for.

- **`perfectionist::utf8_conversion_for_literal_comparison`**
  ([`src/rules/utf8_conversion_for_literal_comparison.rs`](../src/rules/utf8_conversion_for_literal_comparison.rs))
  reaches the same comparison position, also with the UTF-8
  conversions, and reports the operand that **carries the conversion
  of the value** where this rule reports the operand that carries the
  conversion of the **literal**. They compose rather than collide,
  because that rule's suggestion puts no conversion in the literal
  operand for this one to read: `os_str.to_str() == Some("main.rs")`
  becomes `os_str == "main.rs"`, and
  `path.file_name().and_then(|name| name.to_str()) == Some("main.rs")`,
  whose `Option` comes from `file_name()` and so has to stay, becomes
  `path.file_name().map(|value| value.as_encoded_bytes()) == Some(b"main.rs")`.
  Neither literal operand is a call.

  Written by hand, the `file_name()` comparison does carry one:
  [`src/cargo_target.rs`](../src/cargo_target.rs) spells it
  `root.file_name().eq(&Some(OsStr::new("main.rs")))`. This rule
  declines that `OsStr::new` by
  [(d)](#d-the-conversion-carries-nothing-else), because `PartialEq`
  for `Option` compares two of the same type and no literal is an
  `&OsStr`. A fix from one rule does not become the other's
  violation.

- **`perfectionist::costless_to_conversion`**,
  `perfectionist::owned_as_conversion` and
  `perfectionist::unconsumed_into_conversion` hold a conversion
  *method's name* to what its prefix promises, reading the
  declaration. This rule reads call sites and never looks at a
  method's name for anything but recognising it. A method can satisfy
  every one of those rules and still be a conversion this rule
  reports at one of its call sites.

- See [`IMPLEMENTATION_CONVENTIONS.md`](./IMPLEMENTATION_CONVENTIONS.md)
  for cross-cutting conventions that apply to every rule in this
  catalogue, in particular the lint-name namespacing
  (`perfectionist::*`) that every registered lint follows.
