# Prints the folder of Cargo's Artic checkout from `cargo metadata`.
"git+https://github.com/wolfware-labs/artic.git" as $artic
| [.packages[]
    | select(.source // "" | startswith($artic + "?") or startswith($artic + "#"))
    | {source, root: (.manifest_path | gsub("\\\\"; "/") | sub("/crates/[^/]+/Cargo\\.toml$"; ""))}]
| unique
| if length == 1 and (.[0].source | ltrimstr($artic) | test("^\\?rev=[0-9a-f]{40}#"))
  then .[0].root
  else error("expected one Artic revision in Cargo.toml, found: \(map(.source))")
  end
