deno_core::extension!(
  bootstrap,
  deps = [deno_webidl, deno_web],
  esm_entry_point = "ext:bootstrap/bootstrap.js",
  esm = [dir "src/extentions", "bootstrap.js"]
);
