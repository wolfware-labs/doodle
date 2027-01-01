# Prints the folder of Cargo's Artic checkout from `cargo metadata`.
[.packages[] | select(.source // "" | startswith("git+"))] as $git
| ($git | map(.source) | unique) as $sources
| if ($sources | length) != 1 or ($sources[0]
    | test("^git\\+https://github\\.com/wolfware-labs/artic\\.git\\?rev=[0-9a-f]{40}#") | not)
  then error("Artic at one full revision must be the only Git source, found: \($sources)")
  else [$git[].manifest_path | gsub("\\\\"; "/") | capture("^(?<root>.+)/crates/[^/]+/Cargo\\.toml$").root]
    | unique
    | if length == 1 then .[0]
      else error("Artic's crates must be in one crates folder, found: \($git | map(.manifest_path))")
      end
  end
