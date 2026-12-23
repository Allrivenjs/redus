//! Panel de la agenda del día. Es una superficie layer-shell, como waybar o
//! rofi: Hyprland no la acomoda en el mosaico y no mueve las demás ventanas.
//! Los datos y la ubicación de cada reunión los calcula redus (Go).

mod model;
mod ui;

use std::path::PathBuf;
use std::process::ExitCode;

use gtk4 as gtk;
use gtk::prelude::*;

pub struct Args {
    pub file: PathBuf,
    pub redus: PathBuf,
    pub width: i32,
    pub height: i32,
    pub focus: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        file: PathBuf::new(),
        redus: PathBuf::from("redus"),
        width: 860,
        height: 900,
        focus: true,
    };
    let mut it = std::env::args_os().skip(1);
    while let Some(k) = it.next() {
        let k = k.to_string_lossy().into_owned();
        if k == "--no-focus" {
            a.focus = false;
            continue;
        }
        let v = it.next().ok_or(format!("falta el valor de {k}"))?;
        let px = || {
            v.to_string_lossy()
                .parse::<i32>()
                .map_err(|_| format!("{k}: número no válido"))
        };
        match k.as_str() {
            "--file" => a.file = v.into(),
            "--redus" => a.redus = v.into(),
            "--width" => a.width = px()?.max(420),
            "--height" => a.height = px()?.max(320),
            _ => return Err(format!("opción desconocida {k}")),
        }
    }
    if a.file.as_os_str().is_empty() {
        return Err("falta --file (lo lanza `redus agenda`)".into());
    }
    Ok(a)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => std::rc::Rc::new(a),
        Err(e) => {
            eprintln!("redus-panel: {e}");
            return ExitCode::from(2);
        }
    };
    // GApplication es de instancia única: abrirlo de nuevo activa el que ya está
    let app = gtk::Application::builder()
        .application_id("io.github.allrivenjs.redus.panel")
        .build();
    app.connect_activate(move |app| match app.windows().first() {
        Some(w) => ui::refocus(w),
        None => ui::open(app, args.clone()),
    });
    let code = app.run_with_args::<&str>(&[]);
    ExitCode::from(code.get() as u8)
}
