use super::*;

#[test]
fn independent_role_files_extend_both_tables_and_renames_cannot_leave_stale_roles() {
    let previous = (
        imports().iter().map(|name| (*name).to_owned()).collect(),
        exports().iter().map(|name| (*name).to_owned()).collect(),
    );
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crates/horizon-mod-vocab/src/wire/traits");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("Context.import"),
        "Borrowed receive context.",
    )
    .unwrap();
    std::fs::write(directory.join("Handler.export"), "Owned callback.").unwrap();
    let (imported, exported, paths) = declared(root.path()).unwrap();
    assert!(paths.contains(&directory));
    select(imported, exported);
    assert!(imports().contains(&"Context"));
    assert!(exports().contains(&"Handler"));
    assert!(!exports().contains(&"Context"));
    std::fs::remove_file(directory.join("Context.import")).unwrap();
    std::fs::write(directory.join("Replacement.import"), "Replacement context.").unwrap();
    let (imported, exported, _) = declared(root.path()).unwrap();
    select(imported, exported);
    assert!(!imports().contains(&"Context"));
    assert!(imports().contains(&"Replacement"));
    // Concurrent source generation must not replace this thread's selected table.
    std::thread::spawn(|| select(vec!["OtherContext".into()], vec![]))
        .join()
        .unwrap();
    assert!(imports().contains(&"Replacement"));
    assert!(!imports().contains(&"OtherContext"));
    select(previous.0, previous.1);
}

#[test]
fn duplicate_or_ambiguous_roles_and_non_trait_names_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crates/horizon-mod-vocab/src/wire/traits");
    std::fs::create_dir_all(&directory).unwrap();
    for (filename, other) in [
        ("Host.import", None),
        ("Duplicate.import", Some("Duplicate.export")),
        ("not-a-trait.import", None),
    ] {
        let path = directory.join(filename);
        std::fs::write(&path, "Role.").unwrap();
        if let Some(other) = other {
            std::fs::write(directory.join(other), "Conflicting role.").unwrap();
        }
        assert!(declared(root.path()).is_err(), "{filename}");
        std::fs::remove_file(path).unwrap();
        if let Some(other) = other {
            std::fs::remove_file(directory.join(other)).unwrap();
        }
    }
}

/// A handler trait with a resource codec but no role is in neither call table: a mod registering
/// one could not write it into the call.
#[test]
fn every_handler_codec_has_a_role() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (_, exported, _) = declared(&root).unwrap();
    let mut known: HashSet<String> = exported.into_iter().collect();
    known.insert(crate::wire::ERASED.to_owned());
    let mut index = crate::index::Index::new(&root, &[]);
    for shape in crate::capability_providers::key_shapes(&mut index).unwrap() {
        known.extend([shape.handler.clone(), shape.provider()]);
    }
    let mut pending = vec![root.join("crates/horizon-mod-vocab/src")];
    let (mut codecs, mut missing) = (0, Vec::new());
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            let entries = std::fs::read_dir(&path).unwrap();
            pending.extend(entries.map(|entry| entry.unwrap().path()));
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        // `handler!(dyn Trait, "Trait")` and `arc_handler!`; the macros' own arms name no trait.
        for call in source.split("handler!(").skip(1) {
            if !call.trim_start().starts_with("dyn ") {
                continue;
            }
            let name = call.split('"').nth(1).unwrap();
            codecs += 1;
            if !known.contains(name) {
                missing.push(name.to_owned());
            }
        }
    }
    assert!(codecs > 50, "found only {codecs} handler codecs");
    assert!(missing.is_empty(), "add wire/traits/<name>.export for {missing:?}");
}
