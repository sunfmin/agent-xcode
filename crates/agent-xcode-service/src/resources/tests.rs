use std::path::PathBuf;

use super::undeclared;

/// The `factorium.toml` `new` writes for an iOS app, as far as its gate.
const IOS: &str = "[gate]\nfast = \"./gate.sh\"\nresources = [\"ios-simulator\"]\n";

/// A stand-in for factorium in a directory of its own for `test`: it
/// answers `settings --resource <name>` as factorium does, every resource
/// declared, `declared` their JSON; anything else, refused.
fn factorium(test: &str, declared: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "agent-xcode-resources-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let program = root.join("factorium");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\n[ \"$1 $2\" = \"settings --resource\" ] && [ $# -eq 3 ] || exit 1\necho '{{\"resources\": {declared}}}'\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    program
}

#[cfg(unix)]
#[test]
fn a_resource_the_gate_holds_and_the_host_declares_not_is_found_with_the_line_that_declares_it() {
    let program = factorium("undeclared", "{}");
    let found = undeclared(program.to_str().unwrap(), IOS);
    std::fs::remove_dir_all(program.parent().unwrap()).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, Some(3));
    assert!(
        found[0].finding.contains("ios-simulator"),
        "{}",
        found[0].finding
    );
    assert!(
        found[0]
            .fix
            .contains("`factorium settings --resource ios-simulator --slots 1"),
        "{}",
        found[0].fix
    );
}

#[cfg(unix)]
#[test]
fn a_resource_the_host_declares_is_no_finding() {
    let program = factorium(
        "declared",
        r#"{"ios-simulator": {"slots": 1, "note": "an iOS simulator"}}"#,
    );
    let found = undeclared(program.to_str().unwrap(), IOS);
    std::fs::remove_dir_all(program.parent().unwrap()).unwrap();
    assert_eq!(found, []);
}

#[test]
fn a_host_without_factorium_is_no_finding() {
    assert_eq!(undeclared("agent-xcode-no-such-factorium", IOS), []);
}

#[cfg(unix)]
#[test]
fn a_gate_that_holds_only_the_host_or_nothing_asks_nothing() {
    let program = factorium("host", "{}");
    let program = program.to_str().unwrap();
    let found = [
        undeclared(program, "[gate]\nresources = [\"host\"]\n"),
        undeclared(program, "[gate]\nfast = \"./gate.sh\"\n"),
        undeclared(program, "not toml ["),
    ];
    std::fs::remove_dir_all(PathBuf::from(program).parent().unwrap()).unwrap();
    assert_eq!(found, [vec![], vec![], vec![]]);
}
