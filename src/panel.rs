//! Only the temporary settings process initializes OpenGL. Private inherited pipes
//! carry the view and edits, so a slow graphics driver never stalls the tray.
use crate::{
    app::{Command, View},
    ui,
};
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{self, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
};

fn send(mut pipe: impl Write, value: &impl serde::Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    pipe.write_all(&bytes)?;
    pipe.flush()
}

pub struct Link {
    pub view: View,
    pub pid: u32,
    tx: Sender<View>,
}

impl Link {
    pub fn launch(view: View, post: impl Fn(Command) + Send + 'static) -> io::Result<Self> {
        let mut child = process::Command::new(std::env::current_exe()?)
            .arg("--settings-window")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let pid = child.id();
        let (tx, rx) = mpsc::channel::<View>();
        thread::spawn(move || {
            for snapshot in rx {
                if send(&mut input, &snapshot).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(command) = serde_json::from_str(&line) {
                    post(command);
                }
            }
            let _ = child.wait();
            post(Command::Closed);
        });
        let mut link = Self { view, pid, tx };
        link.change(|_| {});
        Ok(link)
    }

    pub fn change(&mut self, edit: impl FnOnce(&mut View)) {
        edit(&mut self.view);
        let _ = self.tx.send(self.view.clone());
        self.view.message = None;
        self.view.edit = None;
        self.view.focus = false;
    }
}

#[derive(Clone)]
pub struct Session {
    pub view: Arc<Mutex<View>>,
}

impl Session {
    pub fn post(&self, cmd: Command) {
        if send(io::stdout().lock(), &cmd).is_err() {
            process::exit(0);
        }
    }
}

pub fn window() -> Result<(), String> {
    let mut first = String::new();
    if io::stdin()
        .read_line(&mut first)
        .map_err(|e| e.to_string())?
        == 0
    {
        return Ok(());
    }
    let initial: View = serde_json::from_str(&first).map_err(|e| e.to_string())?;
    let session = Session {
        view: Arc::new(Mutex::new(initial)),
    };
    let shared = session.view.clone();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(mut next) = serde_json::from_str::<View>(&line) else {
                continue;
            };
            let focus = next.focus;
            let ctx = {
                let mut view = shared.lock().unwrap();
                next.ctx = view.ctx.clone();
                next.message = next.message.or_else(|| view.message.take());
                next.edit = next.edit.or_else(|| view.edit.take());
                *view = next;
                view.ctx.clone()
            };
            if let Some(ctx) = ctx {
                if focus {
                    use eframe::egui::ViewportCommand;
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                ctx.request_repaint();
            }
        }
        // The owner has quit. Never leave a detached settings window behind.
        process::exit(0);
    });
    ui::run(&session).map_err(|e| e.to_string())
}
