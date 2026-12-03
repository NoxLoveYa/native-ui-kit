// Runs before the files are rendered (cargo-generate 0.26, Rhai). No `system::command`: it would need --allow-commands.

let name = variable::get("project-name");

// The package name is also the stem of the app's built-in theme ids (`<name>-dark`): ^[a-z0-9-]{1,48}$ in the kit.
let letters = "abcdefghijklmnopqrstuvwxyz";
if !letters.contains(name.sub_string(0, 1)) {
    abort("The project name must start with a letter (it becomes the package name and the stem of the theme ids).");
}
if name.len() > 40 {
    abort("The project name is longer than 40 characters (the kit's theme id stems are at most 48 characters, and `-light` is added).");
}

// These would collide with the crates the app depends on.
let reserved = ["nuk", "nuk-shell", "nuk-build", "slint"];
if reserved.contains(name) {
    abort("The project name `" + name + "` is the name of a crate the app depends on. Pick another one.");
}

// The copyright year.
variable::set("year", system::date().year.to_string());

// `kit_path` is asked only for `kit_source = "path"`; the example config still renders without it.
if !variable::is_set("kit_path") {
    variable::set("kit_path", "");
}
