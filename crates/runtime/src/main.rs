fn main() -> std::process::ExitCode {
    lekalo_syntax_runtime::serve(
        tree_sitter_rust::LANGUAGE.into(),
        include_str!("../../../runtime/grammar.json"),
    )
}
