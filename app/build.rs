fn main() {
    println!("cargo:rerun-if-env-changed=BOOKI_EDITION");
    println!("cargo::rustc-check-cfg=cfg(booki_dev)");
    let dev = std::env::var("BOOKI_EDITION").ok().as_deref() == Some("dev");
    println!("cargo::rustc-check-cfg=cfg(booki_alpha)");
    let alpha = std::env::var("BOOKI_EDITION").as_deref() == Ok("alpha");
    if alpha {
        println!("cargo:rustc-cfg=booki_alpha");
        println!("cargo:rustc-env=BOOKI_ID=com.booki.dock.alpha");
        println!("cargo:rustc-env=BOOKI_DATA=Booki Alpha");
        println!("cargo:rustc-env=BOOKI_RUN=Booki Alpha");
    } else if dev {
        println!("cargo:rustc-cfg=booki_dev");
        println!("cargo:rustc-env=BOOKI_ID=com.booki.dock.dev");
        println!("cargo:rustc-env=BOOKI_DATA=Booki Dev");
        println!("cargo:rustc-env=BOOKI_RUN=Booki Dev");
    } else {
        println!("cargo:rustc-env=BOOKI_ID=com.booki.dock");
        println!("cargo:rustc-env=BOOKI_DATA=Booki");
        println!("cargo:rustc-env=BOOKI_RUN=Booki");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        resources(dev, alpha);
    }
}

/// What Windows shows of the program: its icon, what it is and what it asks for.
fn resources(dev: bool, alpha: bool) {
    let (name, icons) = if alpha {
        ("Booki Alpha", "icons")
    } else if dev {
        ("Booki Dev", "icons-dev")
    } else {
        ("Booki", "icons")
    };
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let here = here.replace('\\', "/");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("{},0", version.replace('.', ","));
    println!("cargo:rerun-if-changed={icons}/icon.ico");
    println!("cargo:rerun-if-changed={icons}/tray.ico");
    println!("cargo:rerun-if-changed=booki.manifest");
    let text = format!(
        r#"32512 ICON "{here}/{icons}/icon.ico"
32513 ICON "{here}/{icons}/tray.ico"
1 24 "{here}/booki.manifest"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Booki"
      VALUE "FileDescription", "{name}"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "{name}"
      VALUE "ProductVersion", "{version}"
      VALUE "LegalCopyright", "Booki contributors. MIT licensed."
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let file = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("booki.rc");
    std::fs::write(&file, text).unwrap();
    embed_resource::compile(&file, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
