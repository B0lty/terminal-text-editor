//! [Ratatui]: https://github.com/ratatui/ratatui

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListState, Paragraph, Wrap};

use std::fs::File;
use std::fs::OpenOptions;
use std::io::prelude::*;
use std::io::{BufReader, Lines, Result};

use arboard::Clipboard;

#[derive(PartialEq, Eq, Copy, Clone, Debug, PartialOrd, Ord)]
pub struct Vec2 {
    x: usize,
    y: usize,
}

impl Vec2 {
    fn copy(&self) -> Vec2 {
        return Vec2 {
            x: self.x,
            y: self.y,
        };
    }
}

pub struct TextFile {
    text: Vec<String>,
    cursor_pos: Vec2,
    name: String,
    path: String,
    selected: Option<Vec<Vec2>>,
    cursor_colour: [u8; 3],
    screen_scroll: Vec2,
}

#[derive(Clone)]
pub struct TextLine {
    text: String,
    cursor_pos: Vec2,
    screen_scroll: Vec2,
}

pub struct IndxTextLines {
    lines: Vec<TextLine>,
    index: usize,
}

fn build_text_file(name: String, path: String) -> TextFile {
    return TextFile {
        text: vec![String::from("")],
        cursor_pos: Vec2 { x: 0, y: 0 },
        name: name,
        path: path,
        selected: None,
        cursor_colour: [0, 0, 0],
        screen_scroll: Vec2 { x: 0, y: 0 },
    };
}

fn build_cur_col_txt_file(name: String, path: String, cursor_colour: [u8; 3]) -> TextFile {
    let mut tmp = build_text_file(name, path);
    tmp.cursor_colour = cursor_colour;
    return tmp;
}

fn build_text_line() -> TextLine {
    return TextLine {
        text: String::from(""),
        cursor_pos: Vec2 { x: 0, y: 0 },
        screen_scroll: Vec2 { x: 0, y: 0 },
    };
}

fn build_full_text_line(content: String) -> TextLine {
    let length = content.len();
    return TextLine {
        text: content,
        cursor_pos: Vec2 { x: length, y: 0 },
        screen_scroll: Vec2 { x: length, y: 0 },
    };
}

fn build_indx_text_lines() -> IndxTextLines {
    return IndxTextLines {
        lines: vec![build_text_line()],
        index: 0,
    };
}

impl TextLine {
    fn reset(&mut self) {
        self.text = "".to_string();
        self.cursor_pos = Vec2 { x: 0, y: 0 };
    }
}

static CURSOR_COLOUR_NOR: [u8; 3] = [66, 139, 255];
static CURSOR_COLOUR_INS: [u8; 3] = [251, 84, 43];

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    let mut clipboard = Clipboard::new().unwrap();

    let mut typing_state = 0;

    let mut open_file: TextFile = build_cur_col_txt_file(
        "Test.txt".to_string(),
        "C:\\Users\\blank\\Downloads\\".to_string(),
        CURSOR_COLOUR_NOR,
    );

    open_file.text[0].push('\n');

    let mut command_text: TextLine = build_text_line();
    let mut command_result: String = "".to_string();
    let mut prev_commands: IndxTextLines = build_indx_text_lines();

    let mut swapped_to_editing = false;

    ratatui::run(|terminal| {
        loop {
            terminal.draw(|frame| {
                render(
                    frame,
                    &mut open_file,
                    &typing_state,
                    &mut command_text,
                    &command_result,
                )
            })?;
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Release => {
                    if typing_state >= 1 {
                        match key.code {
                            KeyCode::Char('i') => {
                                swapped_to_editing = false;
                                typing_state = 1;
                            }
                            _ => {}
                        }
                    }
                }
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if typing_state == -1 {
                        // Command mode/ Invoke mode
                        match key.code {
                            KeyCode::Char(c) => {
                                if !swapped_to_editing {
                                    if command_text.text.len() != 0 {
                                        command_text.cursor_pos.x += 1;

                                        if command_text.cursor_pos.x == command_text.text.len() + 1
                                        {
                                            command_text.text.push(c);
                                        } else {
                                            command_text
                                                .text
                                                .insert(command_text.cursor_pos.x - 1, c);
                                        }
                                    } else {
                                        command_text.text.push(c);
                                        command_text.cursor_pos.x += 1;
                                    }
                                }
                            }
                            KeyCode::Esc => {
                                typing_state = 0;
                                command_text.reset();
                                prev_commands.index = 0;
                            }
                            KeyCode::Up => {
                                if prev_commands.index + 1 < prev_commands.lines.len() {
                                    prev_commands.index += 1;
                                }
                                command_text = prev_commands.lines[prev_commands.index].clone();
                            }
                            KeyCode::Down => {
                                if prev_commands.index as i32 - 1 >= 0 {
                                    prev_commands.index -= 1;
                                }
                                command_text = prev_commands.lines[prev_commands.index].clone();
                            }
                            KeyCode::Enter => {
                                let mut is_basic = true;

                                prev_commands.index = 0;

                                // Saving command to list of previous commands
                                prev_commands
                                    .lines
                                    .insert(1, build_full_text_line(command_text.text.clone()));

                                // Basic commands
                                match command_text.text.as_str() {
                                    "gavia immer" => {
                                        match insert_at_cursor(
                                            &mut open_file.text,
                                            &mut open_file.cursor_pos,
                                            "what a common loon...".to_string(),
                                        ) {
                                            Ok(value) => command_result = value,
                                            Err(value) => command_result = value.to_string(),
                                        }
                                    }
                                    "write" | "w" => match write_file(&open_file) {
                                        Ok(_) => {
                                            command_result =
                                                format!("Content written successfully.");
                                        }
                                        Err(e) => {
                                            command_result =
                                                format!("Error writing to file: {}", e);
                                        }
                                    },
                                    _ => {
                                        is_basic = false;
                                    }
                                }

                                // Commands with aguments
                                if !is_basic {
                                    let mut command = "".to_string();
                                    let mut argument = "".to_string();
                                    let mut is_arg = false;

                                    for index in 0..command_text.text.len() {
                                        if command_text.text.chars().collect::<Vec<char>>()[index]
                                            == ':'
                                        {
                                            is_arg = true;
                                        }
                                        if is_arg {
                                            argument.push(
                                                command_text.text.chars().collect::<Vec<char>>()
                                                    [index],
                                            );
                                        } else {
                                            command.push(
                                                command_text.text.chars().collect::<Vec<char>>()
                                                    [index],
                                            );
                                        }
                                    }

                                    if argument == "" {
                                        command_result = format!("No argument provided.");
                                    } else {
                                        argument.remove(0);

                                        match command.as_str() {
                                            "rename" => {
                                                open_file.name = argument.clone();
                                                command_result =
                                                    format!("Renamed file to: {}", argument);
                                            }
                                            "relocate" | "rpos" => {
                                                open_file.path = argument.clone();
                                                command_result =
                                                    format!("Relocated file to: {}", argument);
                                            }
                                            "read" | "open" | "r" => {
                                                match read_file(&mut open_file, &argument) {
                                                    Ok(_) => {
                                                        command_result =
                                                            format!("Content read successfully.");
                                                    }
                                                    Err(e) => {
                                                        command_result =
                                                            format!("Error reading file: {}", e);
                                                    }
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }

                                command_text.reset();
                                typing_state = 0;
                            }
                            KeyCode::Backspace => {
                                if command_text.cursor_pos.x <= command_text.text.len()
                                    && command_text.cursor_pos.x != 0
                                {
                                    command_text.text.remove(command_text.cursor_pos.x - 1);
                                    if command_text.cursor_pos.x > 0 {
                                        command_text.cursor_pos.x -= 1;
                                    }
                                }
                            }
                            _ => {}
                        }
                    } else if typing_state == 0 {
                        // Normal mode
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => break Ok(()),
                            KeyCode::Char('i') => {
                                typing_state = 1;
                                swapped_to_editing = true;
                            }
                            KeyCode::Char('h') => cursor_left(&mut open_file),
                            KeyCode::Char('l') => cursor_right(&mut open_file),
                            KeyCode::Char('k') => cursor_up(&mut open_file),
                            KeyCode::Char('j') => cursor_down(&mut open_file),
                            KeyCode::Char(' ') => {
                                typing_state = -1;
                                command_result = "".to_string();
                            }
                            KeyCode::Char('w') => match write_file(&open_file) {
                                Ok(_) => {
                                    command_result = format!("Content written successfully.");
                                }
                                Err(e) => {
                                    command_result = format!("Error writing to file: {}", e);
                                }
                            },
                            _ => {}
                        }
                    } else if typing_state >= 1 {
                        // Insert / editing mode
                        match key.code {
                            KeyCode::Esc => typing_state = 0,
                            KeyCode::Char(c) => {
                                // Prevents characters from being typed while control is pressed
                                if key.modifiers != KeyModifiers::CONTROL {
                                    if !swapped_to_editing {
                                        if open_file.text[open_file.cursor_pos.y].len() != 0 {
                                            open_file.cursor_pos.x += 1;

                                            if open_file.cursor_pos.x
                                                == open_file.text[open_file.cursor_pos.y].len() + 1
                                            {
                                                // open_file.text[open_file.cursor_pos.y].push(c);
                                                let len =
                                                    open_file.text[open_file.cursor_pos.y].len();
                                                open_file.text[open_file.cursor_pos.y]
                                                    .insert(len - 1, c);
                                            } else {
                                                open_file.text[open_file.cursor_pos.y]
                                                    .insert(open_file.cursor_pos.x - 1, c);
                                            }
                                        } else {
                                            open_file.text[open_file.cursor_pos.y].push(c);
                                            open_file.cursor_pos.x += 1;
                                        }
                                    }
                                }
                            }
                            KeyCode::Tab => {
                                if !swapped_to_editing {
                                    let spaces_to_next_tab =
                                        f32::ceil((open_file.cursor_pos.x as f32 + 0.1) / 4.0)
                                            as usize
                                            * 4
                                            - open_file.cursor_pos.x as usize;
                                    if open_file.text[open_file.cursor_pos.y].len() != 0 {
                                        open_file.cursor_pos.x += spaces_to_next_tab;

                                        if open_file.cursor_pos.x
                                            == open_file.text[open_file.cursor_pos.y].len()
                                                + spaces_to_next_tab
                                        {
                                            open_file.text[open_file.cursor_pos.y]
                                                .push_str(" ".repeat(spaces_to_next_tab).as_str());
                                        } else {
                                            open_file.text[open_file.cursor_pos.y].insert_str(
                                                open_file.cursor_pos.x - 1,
                                                " ".repeat(spaces_to_next_tab).as_str(),
                                            );
                                        }
                                    } else {
                                        open_file.text[open_file.cursor_pos.y]
                                            .push_str(" ".repeat(spaces_to_next_tab).as_str());
                                        open_file.cursor_pos.x += spaces_to_next_tab;
                                    }
                                }
                            }
                            KeyCode::Backspace => {
                                if open_file.selected.is_some() {
                                    let mut passed = false;
                                    match &mut open_file.selected {
                                        Some(data) => {
                                            clean_slection(&open_file.text, data);

                                            match remove_selection(
                                                &mut open_file.text,
                                                &mut open_file.cursor_pos,
                                                &data,
                                            ) {
                                                Ok(_) => passed = true,
                                                Err(e) => {
                                                    command_result =
                                                        format!("Error deleting text: {}", e)
                                                }
                                            }
                                        }
                                        _ => {}
                                    }

                                    if passed {
                                        open_file.selected = None;
                                    }
                                } else if open_file.cursor_pos.x
                                    <= open_file.text[open_file.cursor_pos.y].len()
                                    && open_file.cursor_pos.x != 0
                                {
                                    open_file.text[open_file.cursor_pos.y]
                                        .remove(open_file.cursor_pos.x - 1);
                                    if open_file.cursor_pos.x > 0 {
                                        open_file.cursor_pos.x -= 1;
                                    }
                                } else if open_file.cursor_pos.x == 0 && open_file.cursor_pos.y != 0
                                {
                                    let next_ln: String =
                                        open_file.text[open_file.cursor_pos.y].clone();

                                    open_file.cursor_pos.x =
                                        open_file.text[open_file.cursor_pos.y - 1].len() - 1;
                                    if open_file.text[open_file.cursor_pos.y].len() > 0 {
                                        _ = open_file.text[open_file.cursor_pos.y - 1].pop();
                                    }

                                    open_file.text[open_file.cursor_pos.y - 1]
                                        .push_str(next_ln.as_str());

                                    open_file.text.remove(open_file.cursor_pos.y);

                                    open_file.cursor_pos.y -= 1;
                                }
                            }
                            KeyCode::Delete => {
                                if open_file.selected.is_some() {
                                    let mut passed = false;
                                    match &mut open_file.selected {
                                        Some(data) => {
                                            clean_slection(&open_file.text, data);

                                            match remove_selection(
                                                &mut open_file.text,
                                                &mut open_file.cursor_pos,
                                                &data,
                                            ) {
                                                Ok(_) => passed = true,
                                                Err(e) => {
                                                    command_result =
                                                        format!("Error deleting text: {}", e)
                                                }
                                            }
                                        }
                                        _ => {}
                                    }

                                    if passed {
                                        open_file.selected = None;
                                    }
                                } else if open_file.cursor_pos.x
                                    < open_file.text[open_file.cursor_pos.y].len() - 1
                                {
                                    open_file.text[open_file.cursor_pos.y]
                                        .remove(open_file.cursor_pos.x);
                                } else if open_file.cursor_pos.x
                                    == open_file.text[open_file.cursor_pos.y].len() - 1
                                    && open_file.cursor_pos.y != open_file.text.len() - 1
                                {
                                    let next_ln: String =
                                        open_file.text[open_file.cursor_pos.y + 1].clone();
                                    _ = open_file.text[open_file.cursor_pos.y].pop();
                                    open_file.text[open_file.cursor_pos.y]
                                        .push_str(next_ln.as_str());

                                    open_file.text.remove(open_file.cursor_pos.y + 1);
                                }
                            }
                            KeyCode::Enter => {
                                if open_file.cursor_pos.y < u16::MAX as usize {
                                    if open_file.cursor_pos.x
                                        < open_file.text[open_file.cursor_pos.y].len()
                                    {
                                        let line = open_file.text[open_file.cursor_pos.y].clone();
                                        let (before, after) = line.split_at(open_file.cursor_pos.x);

                                        let last = after.to_string();
                                        let mut first = before.to_string();
                                        first.push('\n');

                                        open_file.text[open_file.cursor_pos.y] = first;
                                        open_file.text.insert(open_file.cursor_pos.y + 1, last);
                                    } else {
                                        if open_file.cursor_pos.y < open_file.text.len() {
                                            let mut new_line = "".to_string();
                                            new_line.push('\n');
                                            open_file
                                                .text
                                                .insert(open_file.cursor_pos.y + 1, new_line);
                                        } else {
                                            let mut new_line = "".to_string();
                                            new_line.push('\n');
                                            open_file.text.push(new_line);
                                        }
                                    }

                                    open_file.cursor_pos.y += 1;
                                    open_file.cursor_pos.x = 0;
                                }
                            }

                            _ => {}
                        }
                    }
                    if typing_state != -1 {
                        // NOT Command mode/ Invoke mode
                        match key.code {
                            // Cursor movement for the open file
                            KeyCode::Left => {
                                cursor_left(&mut open_file);

                                if key.modifiers == KeyModifiers::SHIFT {
                                    match &mut open_file.selected {
                                        Some(selected) => {
                                            selected.push(open_file.cursor_pos);
                                        }
                                        None => {
                                            open_file.selected = Some(vec![open_file.cursor_pos])
                                        }
                                    }
                                } else {
                                    open_file.selected = None;
                                }
                            }
                            KeyCode::Right => {
                                cursor_right(&mut open_file);

                                if key.modifiers == KeyModifiers::SHIFT {
                                    match &mut open_file.selected {
                                        Some(selected) => {
                                            selected.push(open_file.cursor_pos);
                                        }
                                        None => {
                                            open_file.selected = Some(vec![open_file.cursor_pos])
                                        }
                                    }
                                } else {
                                    open_file.selected = None;
                                }
                            }
                            KeyCode::Up => {
                                let past_pos = open_file.cursor_pos;

                                cursor_up(&mut open_file);

                                if key.modifiers == KeyModifiers::SHIFT {
                                    for iline in open_file.cursor_pos.y..past_pos.y + 1 {
                                        if iline == open_file.cursor_pos.y {
                                            for ichar in 0..open_file.text[iline].len() {
                                                if ichar >= open_file.cursor_pos.x {
                                                    match &mut open_file.selected {
                                                        Some(selected) => {
                                                            selected
                                                                .push(Vec2 { x: ichar, y: iline });
                                                        }
                                                        None => {
                                                            open_file.selected = Some(vec![Vec2 {
                                                                x: ichar,
                                                                y: iline,
                                                            }])
                                                        }
                                                    }
                                                }
                                            }
                                        } else if iline == past_pos.y {
                                            for ichar in 0..open_file.text[iline].len() {
                                                if ichar <= past_pos.x {
                                                    match &mut open_file.selected {
                                                        Some(selected) => {
                                                            selected
                                                                .push(Vec2 { x: ichar, y: iline });
                                                        }
                                                        None => {
                                                            open_file.selected = Some(vec![Vec2 {
                                                                x: ichar,
                                                                y: iline,
                                                            }])
                                                        }
                                                    }
                                                }
                                            }
                                        } else {
                                            for ichar in 0..open_file.text[iline].len() {
                                                match &mut open_file.selected {
                                                    Some(selected) => {
                                                        selected.push(Vec2 { x: ichar, y: iline });
                                                    }
                                                    None => {
                                                        open_file.selected =
                                                            Some(vec![Vec2 { x: ichar, y: iline }])
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    match &mut open_file.selected {
                                        Some(selected) => {
                                            selected.push(open_file.cursor_pos);
                                        }
                                        None => {
                                            open_file.selected = Some(vec![open_file.cursor_pos])
                                        }
                                    }
                                } else {
                                    open_file.selected = None;
                                }
                            }
                            KeyCode::Down => {
                                let past_pos = open_file.cursor_pos;

                                cursor_down(&mut open_file);

                                if key.modifiers == KeyModifiers::SHIFT {
                                    for iline in past_pos.y..open_file.cursor_pos.y + 1 {
                                        if iline == open_file.cursor_pos.y {
                                            for ichar in 0..open_file.text[iline].len() {
                                                if ichar <= open_file.cursor_pos.x {
                                                    match &mut open_file.selected {
                                                        Some(selected) => {
                                                            selected
                                                                .push(Vec2 { x: ichar, y: iline });
                                                        }
                                                        None => {
                                                            open_file.selected = Some(vec![Vec2 {
                                                                x: ichar,
                                                                y: iline,
                                                            }])
                                                        }
                                                    }
                                                }
                                            }
                                        } else if iline == past_pos.y {
                                            for ichar in 0..open_file.text[iline].len() {
                                                if ichar >= past_pos.x {
                                                    match &mut open_file.selected {
                                                        Some(selected) => {
                                                            selected
                                                                .push(Vec2 { x: ichar, y: iline });
                                                        }
                                                        None => {
                                                            open_file.selected = Some(vec![Vec2 {
                                                                x: ichar,
                                                                y: iline,
                                                            }])
                                                        }
                                                    }
                                                }
                                            }
                                        } else {
                                            for ichar in 0..open_file.text[iline].len() {
                                                match &mut open_file.selected {
                                                    Some(selected) => {
                                                        selected.push(Vec2 { x: ichar, y: iline });
                                                    }
                                                    None => {
                                                        open_file.selected =
                                                            Some(vec![Vec2 { x: ichar, y: iline }])
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    match &mut open_file.selected {
                                        Some(selected) => {
                                            selected.push(open_file.cursor_pos);
                                        }
                                        None => {
                                            open_file.selected = Some(vec![open_file.cursor_pos])
                                        }
                                    }
                                } else {
                                    open_file.selected = None;
                                }
                            }

                            KeyCode::Char('c') => {
                                if key.modifiers == KeyModifiers::CONTROL {
                                    match &mut open_file.selected {
                                        Some(selected) => {
                                            let mut selected_text: String = "".to_string();
                                            clean_slection(&open_file.text, selected);

                                            selected.sort_by_key(|p| (p.y, p.x));
                                            reverse(selected);

                                            for pos in selected {
                                                selected_text.insert(
                                                    0,
                                                    open_file.text[pos.y]
                                                        .chars()
                                                        .collect::<Vec<char>>()[pos.x],
                                                )
                                            }

                                            match clipboard.set_text(selected_text) {
                                                Err(e) => {
                                                    command_result =
                                                        format!("Error copying text: {}", e);
                                                }
                                                _ => {}
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                            KeyCode::Char('v') => {
                                if key.modifiers == KeyModifiers::CONTROL {
                                    match clipboard.get_text() {
                                        Ok(text) => {
                                            match insert_at_cursor(
                                                &mut open_file.text,
                                                &mut open_file.cursor_pos,
                                                text,
                                            ) {
                                                Err(e) => {
                                                    command_result =
                                                        format!("Error inserting text: {}", e)
                                                }
                                                Ok(_) => {
                                                    open_file.selected = None;
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            command_result =
                                                format!("Error fetching clipboard text: {}", e)
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            match typing_state {
                1 => open_file.cursor_colour = CURSOR_COLOUR_INS,
                _ => open_file.cursor_colour = CURSOR_COLOUR_NOR,
            }
        }
    })
}

/// Render the UI.
fn render(
    frame: &mut Frame,
    text_file: &mut TextFile,
    typing_state: &i32,
    command_text: &mut TextLine,
    command_result: &String,
) {
    let vertical = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .spacing(0);
    let horizontal = Layout::horizontal([
        Constraint::Length(20),
        Constraint::Length(1),
        Constraint::Length(7),
        Constraint::Fill(1),
    ])
    .spacing(0);
    let [top, main, bottom, last_cmd] = frame.area().layout(&vertical);
    let [left, _spacer, line_numbers, text] = main.layout(&horizontal);

    // Body / text file data
    render_text_file(
        frame,
        line_numbers,
        text,
        "Text".to_string(),
        true,
        text_file,
    );

    render_wrapped_paragraph(frame, left, String::from(""), String::from("Files"));

    // Title / Name of open file
    let title = Line::from_iter([
        Span::from("File open: '"),
        Span::from(text_file.path.clone()),
        Span::from(text_file.name.clone()).bold(),
        Span::from("'"),
        Span::from(" (Press '"),
        Span::from("q").bold(),
        Span::from("'/'"),
        Span::from("esc").bold(),
        Span::from("' to quit)"),
    ]);
    frame.render_widget(title.centered(), top);

    // Footers
    let footer = Line::from_iter([
        Span::from("'").not_bold(),
        Span::from("i").bold(),
        Span::from("' to enter editing. '").not_bold(),
        Span::from("esc").bold(),
        Span::from("' to exit editing.'").not_bold(),
    ]);
    frame.render_widget(footer.centered(), bottom);

    let bottom_right = Line::from_iter([
        Span::from("Cursor pos: ").not_bold(),
        Span::from(text_file.cursor_pos.x.to_string()).bold(),
        Span::from(":").not_bold(),
        Span::from(text_file.cursor_pos.y.to_string()).bold(),
    ]);
    frame.render_widget(bottom_right.right_aligned(), bottom);

    let mode_text: String;

    if typing_state >= &mut 1 {
        mode_text = String::from("--INSERT--");
    } else if typing_state == &mut -1 {
        mode_text = String::from("--INVOKE--");
    } else {
        mode_text = String::from("--NORMAL--");
    }

    let bottom_left = Line::from(Span::from(mode_text).bold());
    frame.render_widget(bottom_left.left_aligned(), bottom);

    let mut cmd_text = command_text.clone();
    if command_text.text == "".to_string() && command_result != &"".to_string() {
        cmd_text.text = command_result.clone();
    }

    render_command_line(frame, last_cmd, &mut cmd_text, false);
}

/// Render a list.
pub fn render_list(frame: &mut Frame, area: Rect, list_state: &mut ListState) {
    let items = ["item 1", "item 2", "item 3"];
    let list = List::new(items)
        .style(Color::White)
        .highlight_style(Modifier::REVERSED)
        .highlight_symbol(">> ");

    frame.render_stateful_widget(list, area, list_state);
}

/// Has the option to display a cursor at a given position.
pub fn render_text_data(
    frame: &mut Frame,
    area: Rect,
    text: &Vec<String>,
    title: String,
    show_cursor: bool,
    cursor_pos: &Vec2,
) {
    let mut lines: Vec<Line> = vec![Line::from("")];
    for line in 0..text.len() {
        if line == cursor_pos.y {
            let cursor_line: Line;

            if show_cursor {
                if cursor_pos.x > text[line].len() {
                    cursor_line =
                        Line::from_iter([Span::from(text[line].clone()), Span::from(" ")]);
                } else if cursor_pos.x == text[line].len() {
                    cursor_line = Line::from_iter([
                        Span::from(text[line].clone()),
                        Span::from(" ").style(Modifier::REVERSED),
                    ]);
                } else {
                    let mut begin_text = text[line].clone();
                    let mut end_text = begin_text.split_off(cursor_pos.x);
                    let mut cursor_text = String::from("");
                    if end_text.len() > 0 {
                        cursor_text = end_text.remove(0).to_string();
                    }

                    cursor_line = Line::from_iter([
                        Span::from(begin_text),
                        Span::from(cursor_text).style(Modifier::REVERSED),
                        Span::from(end_text),
                    ]);
                }
            } else {
                cursor_line = Line::from(Span::from(text[line].clone()));
            }

            if line == 0 {
                lines[0] = cursor_line;
            } else {
                lines.push(cursor_line);
            }
        } else {
            if line == 0 {
                lines[0] = Line::from(Span::from(text[line].clone()));
            } else {
                lines.push(Line::from(Span::from(text[line].clone())));
            }
        }
    }

    let paragraph = Paragraph::new(lines)
        .style(Color::White)
        .scroll((0, 0))
        .block(Block::bordered().title(title));

    frame.render_widget(paragraph, area);
}

/// Has the option to display a cursor at a given position.
pub fn render_text_file(
    frame: &mut Frame,
    line_area: Rect,
    area: Rect,
    title: String,
    show_cursor: bool,
    TextFile {
        text,
        cursor_pos,
        name: _,
        path: _,
        selected,
        cursor_colour,
        screen_scroll,
    }: &mut TextFile,
) {
    let mut lines: Vec<Line> = vec![Line::from("")];
    let mut number_lines: Vec<Line> = vec![Line::from("")];

    for line in 0..text.len() {
        let current_line: Line;

        if line >= (cursor_pos.y as i32 - area.height as i32) as usize
            || line <= (cursor_pos.y as i32 + area.height as i32) as usize
        {
            match &selected {
                Some(data) => {
                    let mut new_line: String = "".to_string();
                    text[line].clone().chars().into_iter().for_each(|c| {
                        if c == '\n' {
                            new_line.push(' ')
                        } else {
                            new_line.push(c)
                        }
                    });

                    if new_line.len() == 0 {
                        new_line.push(' ');
                    }

                    current_line =
                        highlight_text(&new_line, line, data, &cursor_pos, *cursor_colour);
                }
                None => {
                    if show_cursor {
                        let mut new_line: String = "".to_string();
                        text[line].clone().chars().into_iter().for_each(|c| {
                            if c == '\n' {
                                new_line.push(' ')
                            } else {
                                new_line.push(c)
                            }
                        });

                        if new_line.len() == 0 {
                            new_line.push(' ');
                        }
                        current_line = highlight_text(
                            &new_line,
                            line,
                            &vec![cursor_pos.copy()],
                            cursor_pos,
                            *cursor_colour,
                        );
                    } else {
                        let mut new_line: String = "".to_string();
                        text[line].clone().chars().into_iter().for_each(|c| {
                            if c == '\n' {
                                new_line.push(' ')
                            } else {
                                new_line.push(c)
                            }
                        });

                        if new_line.len() == 0 {
                            new_line.push(' ');
                        }

                        current_line = Line::from(new_line);
                    }
                }
            }
        } else {
            current_line = Line::from("");
        }

        if line == 0 {
            lines[0] = current_line.style(Color::White);
        } else {
            lines.push(current_line.style(Color::White));
        }

        let line_number_text: String;

        if line >= (cursor_pos.y as i32 - area.height as i32) as usize
            || line <= (cursor_pos.y as i32 + area.height as i32) as usize
        {
            line_number_text = format!("{} ", line);
        } else {
            line_number_text = "".to_string();
        }

        if line == 0 {
            if cursor_pos.y == line {
                number_lines[0] = Line::from(line_number_text).style(Color::Blue);
            } else {
                number_lines[0] = Line::from(line_number_text).style(Color::LightBlue);
            }
        } else {
            if cursor_pos.y == line {
                number_lines.push(Line::from(line_number_text).style(Color::Blue));
            } else {
                number_lines.push(Line::from(line_number_text).style(Color::LightBlue));
            }
        }
    }

    if screen_scroll.y
        <= (cursor_pos.y as i32 - area.height as i32 + 5).clamp(0, u16::MAX as i32) as usize
    {
        screen_scroll.y =
            (cursor_pos.y as i32 - area.height as i32 + 5).clamp(0, u16::MAX as i32) as usize;
    } else if screen_scroll.y >= (cursor_pos.y as i32).clamp(0, u16::MAX as i32) as usize {
        screen_scroll.y = (cursor_pos.y as i32 - 1).clamp(0, u16::MAX as i32) as usize;
    }

    if screen_scroll.x
        <= (cursor_pos.x as i32 - area.width as i32 + 5).clamp(0, u16::MAX as i32) as usize
    {
        screen_scroll.x =
            (cursor_pos.x as i32 - area.width as i32 + 5).clamp(0, u16::MAX as i32) as usize;
    } else if screen_scroll.x >= (cursor_pos.x as i32).clamp(0, u16::MAX as i32) as usize {
        screen_scroll.x = (cursor_pos.x as i32 - 1).clamp(0, u16::MAX as i32) as usize;
    }

    let paragraph = Paragraph::new(lines)
        .scroll((screen_scroll.y as u16, screen_scroll.x as u16))
        .block(
            Block::new()
                .borders(Borders::TOP | Borders::BOTTOM | Borders::RIGHT)
                .title(title)
                .white(),
        );

    frame.render_widget(paragraph, area);

    let line_numbers = Paragraph::new(number_lines)
        .alignment(Alignment::Right)
        .scroll((screen_scroll.y as u16, 0))
        .block(
            Block::new()
                .borders(Borders::TOP | Borders::BOTTOM | Borders::LEFT)
                .white(),
        );

    frame.render_widget(line_numbers, line_area);
}

/// Has the option to display a cursor at a given position.
pub fn render_line_data(
    frame: &mut Frame,
    area: Rect,
    TextLine {
        text,
        cursor_pos,
        screen_scroll,
    }: &mut TextLine,
    show_cursor: bool,
) {
    let cursor_line: Line;

    if show_cursor {
        if cursor_pos.x > text.len() {
            cursor_line = Line::from_iter([Span::from(text.clone()), Span::from(" ")]);
        } else if cursor_pos.x == text.len() {
            cursor_line = Line::from_iter([
                Span::from(text.clone()),
                Span::from(" ").style(Modifier::REVERSED),
            ]);
        } else {
            let mut begin_text = text.clone();
            let mut end_text = begin_text.split_off(cursor_pos.x);
            let mut cursor_text = String::from("");
            if end_text.len() > 0 {
                cursor_text = end_text.remove(0).to_string();
            }

            cursor_line = Line::from_iter([
                Span::from(begin_text),
                Span::from(cursor_text).style(Modifier::REVERSED),
                Span::from(end_text),
            ]);
        }
    } else {
        cursor_line = Line::from(Span::from(text.clone()));
    }

    screen_scroll.x =
        (cursor_pos.x as i32 - area.width as i32 + 5).clamp(0, u16::MAX as i32) as usize;

    let paragraph = Paragraph::new(cursor_line)
        .style(Color::White)
        .scroll((0, screen_scroll.x as u16));

    frame.render_widget(paragraph, area);
}

fn render_command_line(frame: &mut Frame, area: Rect, line: &mut TextLine, show_cursor: bool) {
    render_line_data(
        frame,
        area.offset(ratatui::layout::Offset { x: 3, y: 0 }),
        line,
        show_cursor,
    );

    frame.render_widget(
        Clear,
        area.resize(ratatui::layout::Size {
            width: 3,
            height: 1,
        }),
    );

    let widget = Paragraph::new(Span::from(">> ").white());

    frame.render_widget(
        widget,
        area.resize(ratatui::layout::Size {
            width: 3,
            height: 1,
        }),
    );
}

/// Render a long paragraph that wraps text.
pub fn render_wrapped_paragraph(frame: &mut Frame, area: Rect, text: String, title: String) {
    let paragraph = Paragraph::new(Line::from(Span::from(text)))
        .style(Color::White)
        .scroll((0, 0))
        .wrap(Wrap { trim: true })
        .block(Block::bordered().title(title));

    frame.render_widget(paragraph, area);
}

/// Logic for moving the cursor down
fn move_cursor_down(text: &Vec<String>, cursor_pos: &mut Vec2) {
    if cursor_pos.y < text.len() - 1 && cursor_pos.y < u16::MAX as usize {
        if cursor_pos.x < text[cursor_pos.y + 1].len() {
            cursor_pos.y += 1;
        } else if text[cursor_pos.y + 1].len() == 0 {
            cursor_pos.x = 0;
            cursor_pos.y += 1;
        } else {
            cursor_pos.x = (text[cursor_pos.y + 1].len() as i32 - 1).clamp(0, i32::MAX) as usize;
            cursor_pos.y += 1;
        }
    } else if text[cursor_pos.y].len() != 0 && cursor_pos.y == text.len() - 1 {
        cursor_pos.x = (text[cursor_pos.y].len() as i32 - 1).clamp(0, i32::MAX) as usize;
    }
}

/// Logic for moving the cursor up
fn move_cursor_up(text: &Vec<String>, cursor_pos: &mut Vec2) {
    if cursor_pos.y > 0 {
        if cursor_pos.x < text[cursor_pos.y - 1].len() {
            cursor_pos.y -= 1;
        } else if text[cursor_pos.y - 1].len() == 0 {
            cursor_pos.x = (text[cursor_pos.y - 1].len() as i32 - 1).clamp(0, i32::MAX) as usize;
            cursor_pos.y -= 1;
        } else {
            cursor_pos.x = (text[cursor_pos.y - 1].len() as i32 - 1).clamp(0, i32::MAX) as usize;
            cursor_pos.y -= 1;
        }
    } else if cursor_pos.y == 0 {
        cursor_pos.x = 0;
    }
}

/// Logic for moving the cursor left
fn move_cursor_left(text: &Vec<String>, cursor_pos: &mut Vec2) {
    if cursor_pos.x > 0 {
        cursor_pos.x -= 1;
    } else if cursor_pos.x == 0 && cursor_pos.y > 0 {
        cursor_pos.y -= 1;
        cursor_pos.x = (text[cursor_pos.y].len() as i32 - 1).clamp(0, i32::MAX) as usize;
    }
}

/// Logic for moving the cursor right
fn move_cursor_right(text: &Vec<String>, cursor_pos: &mut Vec2) {
    if text[cursor_pos.y].len() != 0
        && cursor_pos.x < ((text[cursor_pos.y].len() as i32 - 1).clamp(0, i32::MAX) as usize)
        && cursor_pos.x < u16::MAX as usize
    {
        cursor_pos.x += 1;
    } else if cursor_pos.x == (text[cursor_pos.y].len() as i32 - 1) as usize
        && cursor_pos.y < (text.len() as i32 - 1) as usize
    {
        cursor_pos.y += 1;
        cursor_pos.x = 0;
    }
}

/// Moves the cursor in a textfile down
pub fn cursor_down(
    TextFile {
        text,
        cursor_pos,
        name: _,
        path: _,
        selected: _,
        cursor_colour: _,
        screen_scroll: _,
    }: &mut TextFile,
) {
    move_cursor_down(text, cursor_pos);
}

/// Moves the cursor in a textfile up
pub fn cursor_up(
    TextFile {
        text,
        cursor_pos,
        name: _,
        path: _,
        selected: _,
        cursor_colour: _,
        screen_scroll: _,
    }: &mut TextFile,
) {
    move_cursor_up(text, cursor_pos)
}

/// Moves the cursor in a textfile left
pub fn cursor_left(
    TextFile {
        text,
        cursor_pos,
        name: _,
        path: _,
        selected: _,
        cursor_colour: _,
        screen_scroll: _,
    }: &mut TextFile,
) {
    move_cursor_left(text, cursor_pos);
}

/// Moves the cursor in a textfile right
pub fn cursor_right(
    TextFile {
        text,
        cursor_pos,
        name: _,
        path: _,
        selected: _,
        cursor_colour: _,
        screen_scroll: _,
    }: &mut TextFile,
) {
    move_cursor_right(text, cursor_pos);
}

/// Writes/overwrites a text file with input data.
pub fn write_file(text_file: &TextFile) -> Result<()> {
    if text_file.text.len() > 1 {
        let file_path = text_file.path.clone() + text_file.name.clone().as_str();
        let mut result: Result<()>;
        let mut line: usize = 1;

        let mut file = File::create(&file_path)?;
        _ = file.lock();

        result = file.write_all(&text_file.text[0].as_bytes());

        _ = file.unlock();

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(true)
            .open(&file_path)?;
        _ = file.lock();

        while result.is_ok() && line < text_file.text.len() {
            result = file.write_all(&text_file.text[line].as_bytes());

            line += 1;
        }

        _ = file.unlock();

        return result;
    } else if text_file.text.len() == 1 {
        let file_path = text_file.path.clone() + text_file.name.clone().as_str();
        let result: Result<()>;

        let mut file = File::create(file_path)?;
        result = file.write_all(text_file.text[0].as_str().as_bytes());

        return result;
    } else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "The given file is empty.",
        ));
    }
}

fn read_lines(file_path: &str) -> Result<Lines<BufReader<File>>> {
    let file = File::open(file_path)?;
    Ok(BufReader::new(file).lines())
}

pub fn read_file(output_file: &mut TextFile, file_path: &String) -> Result<()> {
    let result: Result<()>;
    let mut index: usize = 0;

    let path_data: [String; 2] = seperate_path(&file_path);

    let mut tmp_file = build_cur_col_txt_file(
        path_data[1].clone(),
        path_data[0].clone(),
        CURSOR_COLOUR_NOR,
    );

    match read_lines(&file_path) {
        Ok(lines) => {
            result = Ok(());
            for line in lines {
                if let Ok(ip) = line {
                    if tmp_file.text.len() > index {
                        tmp_file.text[index] = ip;
                    } else {
                        tmp_file.text.push(ip);
                    }

                    if tmp_file.text[index].chars().last() != Some('\n') {
                        tmp_file.text[index].push('\n');
                    }
                    index += 1;
                }
            }

            *output_file = tmp_file;
        }
        Err(e) => result = Err(e),
    }

    return result;
}

fn seperate_path(file_path: &String) -> [String; 2] {
    let mut path = "".to_string();
    let mut name = "".to_string();
    let mut is_path = false;

    for i in 0..file_path.len() {
        let index = file_path.len() - 1 - i;
        if file_path.chars().collect::<Vec<char>>()[index] == '\\' {
            is_path = true;
        }
        if is_path {
            path.insert(0, file_path.chars().collect::<Vec<char>>()[index]);
        } else {
            name.insert(0, file_path.chars().collect::<Vec<char>>()[index]);
        }
    }

    return [path, name];
}

pub fn highlight_text(
    line: &String,
    line_index: usize,
    selection: &Vec<Vec2>,
    cursor_pos: &Vec2,
    cursor_colour: [u8; 3],
) -> Line<'static> {
    let mut vec_line: Vec<Span> = vec![];
    let tmp_line = line.to_owned() + "";

    for char in tmp_line.chars() {
        vec_line.push(Span::from(char.to_string()))
    }

    for pos in selection {
        if pos.y == line_index && pos.x < vec_line.len() {
            vec_line[pos.x] = vec_line[pos.x].clone().patch_style(Style::new().reversed());

            if cursor_pos.y == pos.y && cursor_pos.x == pos.x {
                vec_line[pos.x] = vec_line[pos.x]
                    .clone()
                    .patch_style(Style::new().fg(Color::Rgb(
                        cursor_colour[0],
                        cursor_colour[1],
                        cursor_colour[2],
                    )));
            }
        }
    }

    return Line::from_iter(vec_line);
}

fn insert_text(text: &mut Vec<String>, pos: &Vec2, ins_text: &String) -> Result<String> {
    if pos.y <= text.len() {
        text[pos.y].insert_str(pos.x, &ins_text.as_str());

        return Ok("passed".to_string());
    } else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "The given position is not in range",
        ));
    }
}

pub fn insert_at_cursor(
    text: &mut Vec<String>,
    cursor_pos: &mut Vec2,
    ins_text: String,
) -> Result<String> {
    match insert_text(text, cursor_pos, &ins_text) {
        Ok(value) => {
            cursor_pos.x += ins_text.len();
            return Ok(value);
        }
        Err(value) => return Err(value),
    }
}

pub fn remvdupe(data: &mut Vec<Vec2>) {
    let mut tmp: Vec<Vec2> = vec![];

    for value in data.clone() {
        let mut matches = false;
        for value1 in tmp.clone() {
            if value == value1 {
                matches = true;
            }
        }
        if !matches {
            tmp.push(value);
        }
    }

    *data = tmp;
}

pub fn clean_slection(text: &Vec<String>, selection: &mut Vec<Vec2>) {
    remvdupe(selection);
    let mut tmp_selection: Vec<Vec2> = vec![];

    for pos in &mut *selection {
        if pos.y <= text.len() && pos.x < text[pos.y].len() {
            tmp_selection.push(*pos);
        }
    }

    *selection = tmp_selection;
}

pub fn remove_text(text: &mut Vec<String>, selection: &Vec<Vec2>) -> Result<String> {
    let mut new_text: Vec<String> = vec!["".to_string(); text.len()];
    let mut removable_lines: Vec<usize> = vec![];

    for iline in 0..text.len() {
        let mut changed = false;
        for ichar in 0..text[iline].len() {
            let mut must_remove = false;
            for pos in selection {
                if (Vec2 { x: ichar, y: iline }) == *pos {
                    must_remove = true;
                    changed = true;
                }
            }
            if !must_remove {
                new_text[iline].push(text[iline].chars().collect::<Vec<char>>()[ichar]);
            }
        }
        if changed && new_text[iline] == "".to_string() {
            removable_lines.push(iline);
        }
    }

    if *text != new_text {
        *text = vec![];

        let mut smallest = Vec2 {
            x: u32::MAX as usize,
            y: u32::MAX as usize,
        };
        for pos in selection {
            if pos.y < smallest.y || (pos.y == smallest.y && pos.x < smallest.x) {
                smallest = pos.clone();
            }
        }

        for iline in 0..new_text.len() {
            let mut add_line = true;
            for index in &removable_lines {
                if &iline == index {
                    add_line = false;
                }
                if iline == smallest.y {
                    add_line = true;
                }
            }
            if add_line {
                text.push(new_text[iline].clone())
            }
        }
        if text.len() != new_text.len() {
            if smallest.y + 1 < text.len() {
                let next_ln: String = text[smallest.y + 1].clone();
                text[smallest.y].push_str(next_ln.as_str());

                text.remove(smallest.y + 1);
            }
        }

        if text.len() < 1 {
            text.push("".to_string());
        }

        return Ok("passed".to_string());
    } else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "The selection is out of range.",
        ));
    }
}

pub fn remove_selection(
    text: &mut Vec<String>,
    cursor_pos: &mut Vec2,
    selection: &Vec<Vec2>,
) -> Result<String> {
    match remove_text(text, selection) {
        Ok(value) => {
            let mut smallest = Vec2 {
                x: u32::MAX as usize,
                y: u32::MAX as usize,
            };
            for pos in selection {
                if pos.y < smallest.y || (pos.y == smallest.y && pos.x < smallest.x) {
                    smallest = pos.clone();
                }
            }

            *cursor_pos = smallest;
            // if cursor_pos.x as i32 - 1 > 0 {
            //     cursor_pos.x -= 1;
            // }

            return Ok(value);
        }
        Err(value) => return Err(value),
    }
}

pub fn reverse(vec: &mut Vec<Vec2>) {
    let vec_len = vec.len();
    for index in 0..((vec_len / 2) as f32).floor() as usize {
        let tmp_value = vec[index];

        vec[index] = vec[vec_len - index - 1];
        vec[vec_len - index - 1] = tmp_value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seperate_path() {
        assert_eq!(
            seperate_path(&"C:\\Users\\no_u\\Downloads\\hello.py".to_string()),
            [
                "C:\\Users\\no_u\\Downloads\\".to_string(),
                "hello.py".to_string()
            ]
        )
    }
    #[test]
    fn test_highlight() {
        assert_eq!(
            highlight_text(
                &"Hello".to_string(),
                0,
                &vec![Vec2 { x: 1, y: 0 }, Vec2 { x: 2, y: 0 }],
                &Vec2 { x: 2, y: 0 },
                [10, 10, 10]
            ),
            Line::from_iter(vec![
                Span::from("H"),
                Span::from("e").reversed(),
                Span::from("l").reversed().fg(Color::Rgb(10, 10, 10)),
                Span::from("l"),
                Span::from("o"),
            ])
        )
    }

    #[test]
    fn test_insert_text() {
        let mut text: Vec<String> = vec!["Hello".to_string(), "wld".to_string(), "!".to_string()];
        let passed: bool;

        match insert_text(&mut text, &Vec2 { x: 1, y: 1 }, &"or".to_string()) {
            Ok(_) => passed = true,
            _ => passed = false,
        }

        assert_eq!(passed, true);
        assert_eq!(
            text,
            vec!["Hello".to_string(), "world".to_string(), "!".to_string()]
        )
    }

    #[test]
    fn test_remvdupe() {
        let mut data = vec![
            Vec2 { x: 0, y: 0 },
            Vec2 { x: 0, y: 1 },
            Vec2 { x: 0, y: 0 },
            Vec2 { x: 1, y: 1 },
            Vec2 { x: 1, y: 0 },
            Vec2 { x: 1, y: 1 },
        ];
        remvdupe(&mut data);

        assert_eq!(
            data.sort(),
            vec![
                Vec2 { x: 0, y: 0 },
                Vec2 { x: 0, y: 1 },
                Vec2 { x: 1, y: 0 },
                Vec2 { x: 1, y: 1 }
            ]
            .sort()
        )
    }

    #[test]
    fn test_remove_text() {
        let mut text: Vec<String> = vec![
            "Hxello".to_string(),
            "wxxorldx".to_string(),
            "!".to_string(),
        ];
        let passed: bool;

        match remove_text(
            &mut text,
            &vec![
                Vec2 { x: 1, y: 0 },
                Vec2 { x: 1, y: 1 },
                Vec2 { x: 2, y: 1 },
                Vec2 { x: 7, y: 1 },
            ],
        ) {
            Ok(_) => passed = true,
            _ => passed = false,
        }

        assert_eq!(passed, true);
        assert_eq!(
            text,
            vec!["Hello".to_string(), "world".to_string(), "!".to_string()]
        )
    }

    #[test]
    fn test_remove_selection() {
        let mut text: Vec<String> = vec![
            "Hello\n".to_string(),
            "world\n".to_string(),
            "!\n".to_string(),
        ];
        let mut cursor_pos = Vec2 { x: 2, y: 1 };
        let passed: bool;

        match remove_selection(
            &mut text,
            &mut cursor_pos,
            &vec![
                Vec2 { x: 4, y: 0 },
                Vec2 { x: 5, y: 0 },
                Vec2 { x: 6, y: 0 },
                Vec2 { x: 0, y: 1 },
                Vec2 { x: 1, y: 1 },
                Vec2 { x: 2, y: 1 },
                Vec2 { x: 3, y: 1 },
                Vec2 { x: 4, y: 1 },
                Vec2 { x: 5, y: 1 },
                Vec2 { x: 6, y: 1 },
                Vec2 { x: 7, y: 1 },
            ],
        ) {
            Ok(_) => passed = true,
            _ => passed = false,
        }

        assert_eq!(passed, true);
        assert_eq!(text, vec!["Hell!\n".to_string()]);
        assert_eq!(cursor_pos, Vec2 { x: 4, y: 0 });
    }

    #[test]
    fn test_clean_selection() {
        let text = vec![
            "Hello\n".to_string(),
            "world\n".to_string(),
            "!\n".to_string(),
        ];
        let mut selection = vec![
            Vec2 { x: 3, y: 1 },
            Vec2 { x: 4, y: 1 },
            Vec2 { x: 4, y: 1 },
            Vec2 { x: 5, y: 1 },
            Vec2 { x: 6, y: 1 },
        ];

        clean_slection(&text, &mut selection);

        assert_eq!(
            selection,
            vec![
                Vec2 { x: 3, y: 1 },
                Vec2 { x: 4, y: 1 },
                Vec2 { x: 5, y: 1 }
            ]
        );
    }

    #[test]
    fn test_reverse() {
        let mut vec_even = vec![Vec2 { x: 1, y: 0 }, Vec2 { x: 0, y: 1 }];
        reverse(&mut vec_even);
        assert_eq!(vec_even, vec![Vec2 { x: 0, y: 1 }, Vec2 { x: 1, y: 0 }]);

        let mut vec_odd = vec![
            Vec2 { x: 1, y: 0 },
            Vec2 { x: 0, y: 1 },
            Vec2 { x: 1, y: 1 },
        ];
        reverse(&mut vec_odd);
        assert_eq!(
            vec_odd,
            vec![
                Vec2 { x: 1, y: 1 },
                Vec2 { x: 0, y: 1 },
                Vec2 { x: 1, y: 0 }
            ]
        );
    }
}
