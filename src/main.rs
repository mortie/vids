use std::{env, path::{Path, PathBuf}, process::Command};

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode};
use ratatui::{layout::Rect, style::{Color, Style}, widgets::Paragraph, DefaultTerminal, Frame};

mod state;

use crate::state::{State, ItemType};

fn main() -> Result<()> {
    let terminal = ratatui::init();
    let result = run(terminal);
    ratatui::restore();
    result
}

fn open_file(path: &Path) {
    let cmd;
    if env::consts::OS == "linux" {
        cmd = "xdg-open";
    } else if env::consts::OS == "macos" {
        cmd = "open";
    } else {
        return;
    }

    let _ = Command::new(cmd).arg(path).spawn();
}

fn run(mut terminal: DefaultTerminal) -> Result<()> {
    let mut args = env::args_os();
    args.next();

    let mut state;
    if let Some(path) = args.next() {
        state = State::new(PathBuf::from(path))?;
    } else {
        state = State::new(PathBuf::from("."))?;
    }

    loop {
        terminal.draw(|f| render(f, &mut state))?;
        let evt = event::read()?;
        match evt {
            Event::Key(key) => match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    state.up();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    state.down();
                }
                KeyCode::Backspace => {
                    state.pop();
                }
                KeyCode::Char(' ') => {
                    state.toggle_watched();
                }
                KeyCode::Char('g') => {
                    state.frame.index = 0;
                }
                KeyCode::Char('G') => {
                    if state.items.len() > 0 {
                        state.frame.index = state.items.len() as u32 - 1;
                    }
                }
                KeyCode::Char('{') | KeyCode::Char('[') => {
                    if state.frame.index > 5 {
                        state.frame.index -= 5;
                    } else {
                        state.frame.index = 0;
                    }
                }
                KeyCode::Char('}') | KeyCode::Char(']') => {
                    if state.frame.index < state.items.len() as u32 - 6 {
                        state.frame.index += 5;
                    } else if state.items.len() > 0 {
                        state.frame.index = state.items.len() as u32 - 1;
                    }
                }
                KeyCode::Char('=') => {
                    state.seek_index();
                }
                KeyCode::Char('r') => {
                    let _ = state.load();
                }
                KeyCode::Enter => {
                    let typ = state.item().typ;
                    if typ == ItemType::Directory {
                        let name = state.item().name.clone();
                        state.push(name);
                    } else if typ == ItemType::File {
                        open_file(&state.path());
                        state.set_watched();
                    } else if typ == ItemType::Watched {
                        open_file(&state.path());
                    }
                }
                KeyCode::Char('q') => break Ok(()),
                _ => (),
            },
            _ => (),
        }
    }
}

fn render(frame: &mut Frame, state: &mut State) {
    let area = frame.area();
    frame.render_widget(state.path_str.as_str(), Rect {
        x: 1,
        y: 0,
        width: area.width - 1,
        height: 1,
    });

    if area.height < 5 {
        return;
    }

    let y_count = area.height - 4;
    if state.frame.index < state.frame.scroll {
        state.frame.scroll = state.frame.index;
    }
    if state.frame.index > state.frame.scroll + y_count as u32 {
        state.frame.scroll = state.frame.index - y_count as u32;
    }

    let mut y = 0;
    for (index, item) in state.items.iter().enumerate() {
        if index < state.frame.scroll as usize {
            continue;
        }
        if y > y_count {
            break;
        }

        let highlight = index == state.frame.index as usize;
        let style = match (&item.typ, highlight) {
            (ItemType::File, false) => Style::new(),
            (ItemType::File, true) => Style::new()
                .bold(),
            (ItemType::Watched, false) => Style::new()
                .fg(Color::LightRed),
            (ItemType::Watched, true) => Style::new()
                .fg(Color::LightRed)
                .bold(),
            (ItemType::Directory, false) => Style::new()
                .fg(Color::Blue),
            (ItemType::Directory, true) => Style::new()
                .fg(Color::Blue)
                .bold(),
            (ItemType::Special, false) => Style::new()
                .fg(Color::Yellow),
            (ItemType::Special, true) => Style::new()
                .fg(Color::Yellow)
                .bold(),
        };

        let paragraph = Paragraph::new(item.name.as_str()).style(style);
        frame.render_widget(paragraph, Rect {
            x: 2,
            y: y + 2,
            width: area.width - 2,
            height: 1,
        });

        if highlight {
            frame.render_widget("*", Rect {
                x: 0,
                y: y + 2,
                width: 1,
                height: 1,
            });
        }

        y += 1;
    }

    if let Some(err) = &state.error {
        frame.render_widget(err.as_str(), Rect {
            x: 0,
            y: area.height - 1,
            width: area.width,
            height: 1,
        });
    }
}
