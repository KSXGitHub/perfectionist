use crate::binding_uses::names;
use crate::common::{DefaultState, is_author_written_match};
use crate::rule_index::{Register, rule};
use crate::test_code::item_in_test_code;
use clippy_utils::diagnostics::span_lint_hir_and_then;
use clippy_utils::{is_from_proc_macro, is_lang_item_or_ctor};
use rustc_hir as hir;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_hir::intravisit::{FnKind, Visitor, walk_expr, walk_local};
use rustc_hir::{Expr, ExprKind, HirId, LangItem};
use rustc_lint::{LateContext, LateLintPass, LintStore};
use rustc_middle::hir::nested_filter;
use rustc_middle::ty::{self, AssocContainer};
use rustc_session::{declare_tool_lint, impl_lint_pass};
use rustc_span::{Span, Symbol, kw};
use std::collections::{BTreeSet, HashMap, HashSet};

declare_tool_lint! {
    /// ### What it does
    ///
    /// Flags a `bool` or `Option` parameter that the body branches on
    /// and that no call site chooses at run time: every call in the
    /// crate passes `true`, `false`, `None`, `Some(..)`, or a `const`
    /// holding one of those, so the choice is fixed before the program
    /// runs.
    ///
    /// ### Why restrict this?
    ///
    /// This is a stylistic preference, not a correctness issue. The
    /// parameter asks each caller for a choice none of them makes at
    /// run time, and the body answers it with a branch, so one name
    /// covers two flows whose code is interleaved. Each caller writes
    /// a `true`, a `false` or a `None` that says nothing about which
    /// flow it selects. rust-analyzer's style guide calls the shape
    /// "false sharing".
    ///
    /// ### When it stays silent
    ///
    /// Only a function whose callers can all be seen is judged, so
    /// the rule says nothing about:
    ///
    /// - A function reachable from outside the crate, or one in the
    ///   export table under `#[unsafe(no_mangle)]` or
    ///   `#[export_name]`.
    /// - A trait method, whose signature the trait fixes.
    /// - A function nothing calls, or one used as a value as well,
    ///   which passing it to `map` or storing it in a struct does.
    /// - A function a macro produced, and an argument a macro's body
    ///   wrote. A literal the author wrote at a macro's call site is
    ///   still that literal, even where a macro passes it along.
    /// - A parameter the signature leaves unnamed, written `_`.
    /// - A parameter no branch in the body reads: one the body only
    ///   passes on, or stores, or hands to a method that branches on
    ///   it. An `if` condition, a `match` scrutinee or guard, and a
    ///   `let ... else` initialiser each count as a branch wherever
    ///   they name the parameter, a call's argument included, and a
    ///   closure the body writes or a macro it invokes counts as the
    ///   body. A binding the body copies the parameter into stands in
    ///   for it; a binding it computes from the parameter does not, so
    ///   `match checked(flag)` counts as a branch on `flag` where
    ///   `let result = checked(flag);` followed by `match result` does
    ///   not.
    /// - A parameter that only reaches a `?`, an `.await` or a `for`
    ///   loop through a call it is an argument of, as in
    ///   `checked(flag)?`. Each of those counts as a branch on the
    ///   value it is applied to: the parameter itself, a binding that
    ///   stands in for it, or the receiver a chain of method calls
    ///   starts from, so `key?` and `key.as_ref()?` both count as a
    ///   branch on `key`. A branch written inside the expression they
    ///   apply to still counts.
    /// - An argument that is none of those forms and names no `const`
    ///   holding one. A `const` another crate declares does not count,
    ///   and nor does an expression computed from a `const`.
    /// - Test code, unless `exempt_tests` is `false`.
    ///
    /// The callers counted are those of the compilation the lint runs
    /// in, so one a `#[cfg]` configures out is not among them, and two
    /// builds of one crate can read the same parameter differently.
    ///
    /// ### Interaction with Clippy
    ///
    /// `clippy::fn_params_excessive_bools` (`pedantic`) counts the
    /// `bool` parameters of a signature regardless of what the body
    /// does with them or how they are called. This rule reads both, so
    /// a single `bool` that every caller hard-codes and the body
    /// branches on is caught, while a `bool` a caller really computes
    /// is not.
    ///
    /// ### Example
    ///
    /// **Avoid:**
    ///
    /// ```rust,ignore
    /// fn list(entries: &[Entry]) -> String { render(entries, false) }
    /// fn list_verbose(entries: &[Entry]) -> String { render(entries, true) }
    ///
    /// fn render(entries: &[Entry], with_sizes: bool) -> String {
    ///     entries
    ///         .iter()
    ///         .map(|entry| match with_sizes {
    ///             true => format!("{} ({})\n", entry.name, entry.size),
    ///             false => format!("{}\n", entry.name),
    ///         })
    ///         .collect()
    /// }
    /// ```
    ///
    /// **Prefer:**
    ///
    /// ```rust,ignore
    /// fn list(entries: &[Entry]) -> String {
    ///     entries.iter().map(|entry| format!("{}\n", entry.name)).collect()
    /// }
    ///
    /// fn list_verbose(entries: &[Entry]) -> String {
    ///     entries
    ///         .iter()
    ///         .map(|entry| format!("{} ({})\n", entry.name, entry.size))
    ///         .collect()
    /// }
    /// ```
    pub perfectionist::CONSTANT_BRANCH_PARAMETER,
    Warn,
    "`bool` or `Option` parameter the body branches on and no call site computes",
    report_in_external_macro: false
}

const CONFIG_KEY: &str = "perfectionist::constant_branch_parameter";

#[derive(Debug, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "snake_case")]
struct Config {
    /// Whether test code is left alone: a function inside a
    /// `#[cfg(test)]` module, a `#[test]` function, or an
    /// integration-test or benchmark target. A call made from test
    /// code to a production function counts as a call site whichever
    /// way this is set. Defaults to `true`.
    exempt_tests: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { exempt_tests: true }
    }
}

/// What a call site passed for one parameter.
#[derive(Debug, Clone, Copy)]
enum Argument {
    Literal(Literal),
    Computed,
}

/// A literal a call site fixed a parameter to, written at the call or
/// held by a `const` named there. The variants are declared in the
/// order the breakdown lists them, since a `BTreeSet` of this type
/// yields them in that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Literal {
    True,
    False,
    None,
    Some,
}

impl Literal {
    fn text(self) -> &'static str {
        match self {
            Literal::True => "`true`",
            Literal::False => "`false`",
            Literal::None => "`None`",
            Literal::Some => "`Some(..)`",
        }
    }

    /// What to tell the reader where every call passes this literal.
    fn sole_help(self) -> &'static str {
        match self {
            Literal::True | Literal::False | Literal::None => {
                "drop the parameter and inline the value it always has"
            }
            // What every call agrees on is that the parameter is
            // never absent. Whether they also agree on the value the
            // `Some` holds is not measured, so the help names the
            // `Option` as what to drop and stops there.
            Literal::Some => {
                "take what the `Some` holds rather than the `Option`, since no call site leaves \
                 it out"
            }
        }
    }
}

/// Which pair of routes out a parameter whose cases differ is offered.
///
/// No count reaches the reader: how many parameters qualify depends on
/// which callers a `#[cfg]` configures in, so a number in the help
/// would differ between two builds of one crate.
#[derive(Debug, Clone, Copy)]
enum Advice {
    /// The function holds one such parameter, so a function per case
    /// is two functions.
    SplitTheFunction,
    /// It holds several, where a function per case would be one per
    /// combination.
    NameTheCase,
}

impl Advice {
    /// Which routes to offer the parameters of one function.
    ///
    /// Only a parameter whose cases differ is told to split, so those
    /// are the ones that would multiply. A parameter every call passes
    /// the same literal is told to drop it instead, and dropping
    /// several of those multiplies nothing.
    fn for_function(found: &[(&Parameter, BTreeSet<Literal>)]) -> Self {
        let differing = found.iter().filter(|(_, tally)| tally.len() > 1).count();
        match differing > 1 {
            true => Advice::NameTheCase,
            false => Advice::SplitTheFunction,
        }
    }

    fn helps(self) -> Vec<&'static str> {
        match self {
            Advice::SplitTheFunction => vec![
                "either give each case its own function, sharing only code that does not read \
                 the parameter",
                "or let the parameter carry data the body uses rather than a branch it picks",
            ],
            Advice::NameTheCase => vec![
                "either name the case with one parameter the body matches on, rather than a flag \
                 per decision",
                "or split the function along the concern each flag guards, where the flags do \
                 not interact",
            ],
        }
    }
}

/// A `bool` or `Option` parameter of a function under judgement.
struct Parameter {
    /// Position among the body's parameters, `self` included.
    index: usize,
    name: Symbol,
    span: Span,
}

struct Candidate {
    name: Symbol,
    hir_id: HirId,
    parameters: Vec<Parameter>,
}

pub struct ConstantBranchParameter {
    config: Config,
    candidates: HashMap<LocalDefId, Candidate>,
    calls: HashMap<LocalDefId, Vec<Vec<Argument>>>,
    used_as_value: HashSet<LocalDefId>,
    /// Callee expressions of calls already recorded, so the path
    /// expression a call goes through is not also taken for a use as
    /// a value.
    callees: HashSet<HirId>,
}

impl_lint_pass!(ConstantBranchParameter => [CONSTANT_BRANCH_PARAMETER]);

impl Register for rule::ConstantBranchParameter {
    const DEFAULT_STATE: DefaultState = DefaultState::Active;

    fn register_lint(lint_store: &mut LintStore) {
        lint_store.register_lints(&[CONSTANT_BRANCH_PARAMETER]);
    }

    fn register_pass(lint_store: &mut LintStore) {
        lint_store.register_late_lint_pass(Box::new(|_| {
            Box::new(ConstantBranchParameter {
                config: dylint_linting::config_or_default(CONFIG_KEY),
                candidates: HashMap::new(),
                calls: HashMap::new(),
                used_as_value: HashSet::new(),
                callees: HashSet::new(),
            })
        }));
    }
}

impl<'tcx> LateLintPass<'tcx> for ConstantBranchParameter {
    fn check_fn(
        &mut self,
        cx: &LateContext<'tcx>,
        kind: FnKind<'tcx>,
        _decl: &'tcx hir::FnDecl<'tcx>,
        body: &'tcx hir::Body<'tcx>,
        span: Span,
        def_id: LocalDefId,
    ) {
        let (FnKind::ItemFn(ident, ..) | FnKind::Method(ident, ..)) = kind else {
            return;
        };
        if cx.tcx.def_span(def_id).from_expansion() {
            return;
        }
        // `is_reachable` rather than `is_exported`: method resolution
        // needs the type to be reachable, not nameable, so a `pub`
        // method of a `pub` type in a private module is callable from
        // another crate once a public signature hands that type out.
        if cx.tcx.effective_visibilities(()).is_reachable(def_id) {
            return;
        }
        // A symbol in the export table is callable from outside Rust.
        if cx.tcx.codegen_fn_attrs(def_id).contains_extern_indicator() {
            return;
        }
        // A trait fixes the signature of its methods.
        if let Some(assoc) = cx.tcx.opt_associated_item(def_id.to_def_id())
            && !matches!(assoc.container, AssocContainer::InherentImpl)
        {
            return;
        }
        if self.config.exempt_tests && item_in_test_code(cx, def_id) {
            return;
        }
        let inputs = cx
            .tcx
            .fn_sig(def_id)
            .instantiate_identity()
            .skip_binder()
            .inputs();
        let parameters: Vec<Parameter> = body
            .params
            .iter()
            .zip(inputs)
            .enumerate()
            .filter(|(_, (_, input))| is_bool_or_option(cx, **input))
            .filter_map(|(index, (param, _))| {
                // An `async fn` lowers a `_` parameter to a binding of
                // the name `_`, so the name rather than the pattern is
                // what tells it from the `_` of a plain `fn`.
                let hir::PatKind::Binding(_, binding, ident, None) = param.pat.kind else {
                    return None;
                };
                if ident.name == kw::Underscore {
                    return None;
                }
                // A body that only passes the parameter on has no two
                // flows to separate, so what the call sites pass is not
                // on its own a reason to report.
                if !branches_on(cx, body, binding) {
                    return None;
                }
                Some(Parameter {
                    index,
                    name: ident.name,
                    span: param.span,
                })
            })
            .collect();
        if parameters.is_empty() {
            return;
        }
        // Text-based, and slower than this function's span checks,
        // so it runs only once a parameter has been found to report. A
        // derive that stamps a user span on its whole output leaves
        // every one of those checks nothing to find.
        if is_from_proc_macro(
            cx,
            &(&kind, body, cx.tcx.local_def_id_to_hir_id(def_id), span),
        ) {
            return;
        }
        self.candidates.insert(
            def_id,
            Candidate {
                name: ident.name,
                hir_id: cx.tcx.local_def_id_to_hir_id(def_id),
                parameters,
            },
        );
    }

    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        match expr.kind {
            ExprKind::Call(callee, args) => {
                let ExprKind::Path(qpath) = &callee.kind else {
                    return;
                };
                let Some(def_id) = local_fn(cx.qpath_res(qpath, callee.hir_id)) else {
                    return;
                };
                self.callees.insert(callee.hir_id);
                self.record_call(cx, def_id, args.iter());
            }
            ExprKind::MethodCall(_, receiver, args, _) => {
                let Some(def_id) = cx
                    .typeck_results()
                    .type_dependent_def_id(expr.hir_id)
                    .and_then(DefId::as_local)
                else {
                    return;
                };
                self.record_call(cx, def_id, core::iter::once(receiver).chain(args));
            }
            ExprKind::Path(qpath) => {
                if self.callees.contains(&expr.hir_id) {
                    return;
                }
                if let Some(def_id) = local_fn(cx.qpath_res(&qpath, expr.hir_id)) {
                    self.used_as_value.insert(def_id);
                }
            }
            _ => {}
        }
    }

    fn check_crate_post(&mut self, cx: &LateContext<'tcx>) {
        let mut candidates: Vec<_> = self.candidates.drain().collect();
        candidates.sort_by_key(|(_, candidate)| candidate.parameters[0].span);
        for (def_id, candidate) in candidates {
            let Some(calls) = self.calls.remove(&def_id) else {
                continue;
            };
            if self.used_as_value.contains(&def_id) {
                continue;
            }
            // Every parameter is judged before any is reported, since
            // what to advise one of them turns on how many of the rest
            // qualify.
            let found: Vec<(&Parameter, BTreeSet<Literal>)> = candidate
                .parameters
                .iter()
                .filter_map(|parameter| {
                    let mut tally: BTreeSet<Literal> = BTreeSet::new();
                    let literal_only = calls.iter().all(|call| {
                        match call.get(parameter.index) {
                            Some(Argument::Literal(literal)) => {
                                tally.insert(*literal);
                                true
                            }
                            // A call recording fewer arguments than the
                            // body has parameters cannot be read for
                            // this one, so it is taken the way a
                            // computed argument is.
                            Some(Argument::Computed) | None => false,
                        }
                    });
                    if !literal_only {
                        return None;
                    }
                    Some((parameter, tally))
                })
                .collect();
            let advice = Advice::for_function(&found);
            for (parameter, tally) in &found {
                emit(cx, &candidate, parameter, tally, advice);
            }
        }
    }
}

impl ConstantBranchParameter {
    /// Record one call of `def_id`, aligning `args` to the body's
    /// parameters: a method call's receiver is parameter zero.
    fn record_call<'tcx>(
        &mut self,
        cx: &LateContext<'tcx>,
        def_id: LocalDefId,
        args: impl Iterator<Item = &'tcx Expr<'tcx>>,
    ) {
        let arguments = args.map(|arg| classify(cx, arg)).collect();
        self.calls.entry(def_id).or_default().push(arguments);
    }
}

/// The local function or inherent method `res` names, if any.
fn local_fn(res: Res) -> Option<LocalDefId> {
    let Res::Def(DefKind::Fn | DefKind::AssocFn, def_id) = res else {
        return None;
    };
    def_id.as_local()
}

fn is_bool_or_option(cx: &LateContext<'_>, ty: ty::Ty<'_>) -> bool {
    match ty.kind() {
        ty::Bool => true,
        ty::Adt(def, _) => cx.tcx.is_lang_item(def.did(), LangItem::Option),
        _ => false,
    }
}

/// Whether `body` picks between two flows on the parameter bound at
/// `binding`: the condition of an `if`, what a `match` chooses on (which
/// [`match_decider`] reads) or one of its guards, or the initialiser of a
/// `let ... else`.
///
/// Closure bodies are walked as well, since a branch written inside one
/// is still this body choosing on its own parameter. A body that only
/// passes the parameter on, or stores it, chooses nothing on it, and
/// splitting it would leave the two halves identical.
///
/// A binding the body initialises from the parameter, written
/// `let other = parameter;`, is followed too. Lowering an `async fn`
/// writes exactly that statement at the head of the coroutine body, so
/// without following it no `async fn` would ever be read as branching.
/// An initialiser that computes anything, `!parameter` among them, is
/// not followed.
fn branches_on<'tcx>(cx: &LateContext<'tcx>, body: &'tcx hir::Body<'tcx>, binding: HirId) -> bool {
    struct Find<'a, 'tcx> {
        cx: &'a LateContext<'tcx>,
        bindings: Vec<HirId>,
        found: bool,
    }
    impl<'tcx> Find<'_, 'tcx> {
        fn decide(&mut self, decider: &'tcx Expr<'tcx>) {
            self.found |= names(self.cx, decider, &self.bindings);
        }
    }
    impl<'tcx> Visitor<'tcx> for Find<'_, 'tcx> {
        type NestedFilter = nested_filter::OnlyBodies;

        fn maybe_tcx(&mut self) -> Self::MaybeTyCtxt {
            self.cx.tcx
        }

        fn visit_expr(&mut self, expr: &'tcx Expr<'tcx>) {
            if self.found {
                return;
            }
            match expr.kind {
                ExprKind::If(condition, ..) => self.decide(condition),
                ExprKind::Match(scrutinee, arms, source) => {
                    if let Some(decider) = match_decider(scrutinee, source) {
                        self.decide(decider);
                    }
                    for guard in arms.iter().filter_map(|arm| arm.guard) {
                        self.decide(guard);
                    }
                }
                _ => {}
            }
            walk_expr(self, expr);
        }

        fn visit_local(&mut self, local: &'tcx hir::LetStmt<'tcx>) {
            if let Some(initialiser) = local.init {
                // A `let ... else` chooses between the statements below
                // it and the diverging block, which is what an `if let`
                // chooses written as a statement.
                if local.els.is_some() {
                    self.decide(initialiser);
                }
                // The statements are walked in source order, so a
                // binding is followed from the one that names it.
                if let ExprKind::Path(_) = initialiser.kind
                    && let hir::PatKind::Binding(_, alias, _, None) = local.pat.kind
                    && names(self.cx, initialiser, &self.bindings)
                {
                    self.bindings.push(alias);
                }
            }
            walk_local(self, local);
        }
    }
    let mut find = Find {
        cx,
        bindings: vec![binding],
        found: false,
    };
    find.visit_body(body);
    find.found
}

/// What a `match` chooses its arm on, or `None` where that is a value
/// no binding holds.
///
/// A `match` the author wrote chooses on its whole scrutinee. The
/// scrutinee of one that `?`, `.await` or a `for` loop lowers to is a
/// lang-item call the lowering wrote, wrapping the operand the author
/// wrote, so that operand is what it chooses on. The operand decides
/// only through the value it starts from: a binding, or the receiver a
/// chain of method calls starts from, so that `key?`, `key.as_ref()?`
/// and `for value in key.iter()` each choose on `key`. An operand that
/// starts from anything else, such as a call the parameter is an
/// argument of, chooses on what that call returns, a value the rule no
/// more follows than it follows `let result = checked(flag);`. The walk
/// still enters the operand, so a branch written inside it is found.
fn match_decider<'tcx>(
    scrutinee: &'tcx Expr<'tcx>,
    source: hir::MatchSource,
) -> Option<&'tcx Expr<'tcx>> {
    if is_author_written_match(source) {
        return Some(scrutinee);
    }
    let ExprKind::Call(_, [operand]) = scrutinee.kind else {
        return None;
    };
    let mut origin = operand;
    while let ExprKind::MethodCall(_, receiver, ..) = origin.kind {
        origin = receiver;
    }
    matches!(origin.kind, ExprKind::Path(_)).then_some(origin)
}

/// Whether `qpath`, resolved at `hir_id`, names `item`'s constructor.
fn is_ctor_of(cx: &LateContext<'_>, qpath: &hir::QPath<'_>, hir_id: HirId, item: LangItem) -> bool {
    matches!(
        cx.qpath_res(qpath, hir_id),
        Res::Def(DefKind::Ctor(..), def_id) if is_lang_item_or_ctor(cx, def_id, item),
    )
}

/// What `arg` is at its call site.
///
/// Written as guard clauses rather than one `match`, so that every
/// argument no literal shape claims reaches a single `Computed`. A
/// `match` would need one `Computed` arm per shape, and a fixture
/// reaching every one of them is a fixture written for the rule's
/// structure rather than for a shape real code takes.
fn classify<'tcx>(cx: &LateContext<'tcx>, arg: &Expr<'tcx>) -> Argument {
    match literal_value(cx, arg) {
        // The shapes `literal_value` reads come off the HIR; this check
        // reads the source text under the span, which is why it runs
        // last and only on an argument a literal has already claimed. A
        // derive that stamps a user span on its whole output leaves
        // `literal_value`'s own span check nothing to find, and no
        // cheaper check finds it either.
        //
        // Reading the text is also what it costs: a report is lost
        // wherever that text is not what the pattern expects, so a
        // comment inside a `Some(..)` argument, or an `r#Some` or
        // `r#None` spelling, spares the parameter. A report lost that
        // way costs less than the one the check prevents, which lands
        // on a parameter the author cannot change.
        Some(literal) if !is_from_proc_macro(cx, arg) => Argument::Literal(literal),
        _ => Argument::Computed,
    }
}

/// Which literal `arg` fixes its parameter to, if any: the one it is
/// written as, or the one a `const` it names holds.
fn literal_value<'tcx>(cx: &LateContext<'tcx>, arg: &Expr<'tcx>) -> Option<Literal> {
    // Everything below reads what the author wrote at the call, so an
    // argument a macro's body wrote is nobody's to change.
    if arg.span.from_expansion() {
        return None;
    }
    if let Some(literal) = literal_shape(cx, arg) {
        return Some(literal);
    }
    // A `const` settles the value where it is written rather than at
    // the call, which leaves the parameter as fixed as a literal does.
    // The value is read from the expression the `const` is written as,
    // so only a `const` this crate declares has one to read, and an
    // expression computed from a `const` holds none.
    if let ExprKind::Path(qpath) = arg.kind
        && let Res::Def(DefKind::Const { .. } | DefKind::AssocConst { .. }, def_id) =
            cx.qpath_res(&qpath, arg.hir_id)
        && let Some(local) = def_id.as_local()
        && let Some(declaration) = cx.tcx.hir_maybe_body_owned_by(local)
    {
        return literal_shape(cx, declaration.value);
    }
    None
}

/// Which literal `arg` is written as, by its shape alone.
fn literal_shape(cx: &LateContext<'_>, arg: &Expr<'_>) -> Option<Literal> {
    if let ExprKind::Lit(lit) = arg.kind
        && let rustc_ast::LitKind::Bool(value) = lit.node
    {
        return Some(match value {
            true => Literal::True,
            false => Literal::False,
        });
    }
    // `None` names the constructor, where `Some(value)` calls it.
    if let ExprKind::Path(qpath) = arg.kind
        && is_ctor_of(cx, &qpath, arg.hir_id, LangItem::OptionNone)
    {
        return Some(Literal::None);
    }
    if let ExprKind::Call(callee, [_]) = arg.kind
        && let ExprKind::Path(qpath) = &callee.kind
        && is_ctor_of(cx, qpath, callee.hir_id, LangItem::OptionSome)
    {
        return Some(Literal::Some);
    }
    None
}

fn emit(
    cx: &LateContext<'_>,
    candidate: &Candidate,
    parameter: &Parameter,
    tally: &BTreeSet<Literal>,
    advice: Advice,
) {
    let function = candidate.name;
    let name = parameter.name;
    let (message, helps): (String, Vec<&str>) = if let [only] = tally.iter().collect::<Vec<_>>()[..]
    {
        let literal = only.text();
        (
            format!("parameter `{name}` of `{function}` is always passed {literal}"),
            vec![only.sole_help()],
        )
    } else {
        // The literals, and not how many call sites passed each:
        // a count is a fact about the compilation rather than about
        // the code, since a `#[cfg]` configures callers in and out,
        // and two counts of one parameter would reach the reader as
        // two warnings cargo cannot tell are the same.
        let breakdown: Vec<&str> = tally.iter().map(|literal| literal.text()).collect();
        let breakdown = breakdown.join(", ");
        (
            format!(
                "parameter `{name}` of `{function}` is only ever passed a constant: {breakdown}",
            ),
            advice.helps(),
        )
    };
    span_lint_hir_and_then(
        cx,
        CONSTANT_BRANCH_PARAMETER,
        candidate.hir_id,
        parameter.span,
        message,
        |diag| {
            for help in helps {
                diag.help(help);
            }
        },
    );
}
