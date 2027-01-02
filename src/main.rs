//! [Ratatui]: https://github.com/ratatui/ratatui

use color_eyre::eyre::{ErrReport, Result, eyre};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListState, Paragraph, Wrap};

use std::fs::File;
use std::io::prelude::*;
use std::io::{BufReader, Lines};

use arboard::Clipboard;

#[derive(PartialEq)]
enum Mode {
    Normal,
    Insert,
    Command,
}

#[derive(PartialEq, Eq, Copy, Clone, Debug, PartialOrd, Ord)]
pub struct Vec2 {
    x: usize,
    y: usize,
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

impl TextFile {
    fn new(name: String, path: String, cursor_colour: [u8; 3]) -> TextFile {
        TextFile {
            text: vec![String::from("")],
            cursor_pos: Vec2 { x: 0, y: 0 },
            name,
            path,
            selected: None,
            cursor_colour,
            screen_scroll: Vec2 { x: 0, y: 0 },
        }
    }
    fn insert_at_cursor(&mut self, text: &str) -> Result<()> {
        let value = insert_text(&mut self.text, &self.cursor_pos, text)?;
        self.cursor_pos.x += text.len();
        Ok(value)
    }
    fn delete_selection(&mut self) -> Result<String> {
        if let Some(selection) = self.selected.take() {
            let value = remove_text(&mut self.text, &selection)?;
            let mut smallest = Vec2 {
                x: u32::MAX as usize,
                y: u32::MAX as usize,
            };
            for pos in selection {
                if pos.y < smallest.y || (pos.y == smallest.y && pos.x < smallest.x) {
                    smallest = pos;
                }
            }

            self.cursor_pos = smallest;

            Ok(value)
        } else {
            Err(eyre!("Selection is empty."))
        }
    }

    /// Logic for moving the cursor down
    fn cursor_down(&mut self) {
        if self.cursor_pos.y < self.text.len() - 1 && self.cursor_pos.y < u16::MAX as usize {
            if self.cursor_pos.x < self.text[self.cursor_pos.y + 1].len() {
                self.cursor_pos.y += 1;
            } else if self.text[self.cursor_pos.y + 1].is_empty() {
                self.cursor_pos.x = 0;
                self.cursor_pos.y += 1;
            } else {
                self.cursor_pos.x =
                    (self.text[self.cursor_pos.y + 1].len() as i32 - 1).clamp(0, i32::MAX) as usize;
                self.cursor_pos.y += 1;
            }
        } else if !self.text[self.cursor_pos.y].is_empty()
            && self.cursor_pos.y == self.text.len() - 1
        {
            self.cursor_pos.x =
                (self.text[self.cursor_pos.y].len() as i32 - 1).clamp(0, i32::MAX) as usize;
        }
    }

    /// Logic for moving the cursor up
    fn cursor_up(&mut self) {
        if self.cursor_pos.y > 0 {
            if self.cursor_pos.x < self.text[self.cursor_pos.y - 1].len() {
                self.cursor_pos.y -= 1;
            } else {
                self.cursor_pos.x =
                    (self.text[self.cursor_pos.y - 1].len() as i32 - 1).clamp(0, i32::MAX) as usize;
                self.cursor_pos.y -= 1;
            }
        } else if self.cursor_pos.y == 0 {
            self.cursor_pos.x = 0;
        }
    }

    /// Logic for moving the cursor left
    fn cursor_left(&mut self) {
        if self.cursor_pos.x > 0 {
            self.cursor_pos.x -= 1;
        } else if self.cursor_pos.x == 0 && self.cursor_pos.y > 0 {
            self.cursor_pos.y -= 1;
            self.cursor_pos.x =
                (self.text[self.cursor_pos.y].len() as i32 - 1).clamp(0, i32::MAX) as usize;
        }
    }

    /// Logic for moving the cursor right
    fn cursor_right(&mut self) {
        if !self.text[self.cursor_pos.y].is_empty()
            && self.cursor_pos.x
                < ((self.text[self.cursor_pos.y].len() as i32 - 1).clamp(0, i32::MAX) as usize)
            && self.cursor_pos.x < u16::MAX as usize
        {
            self.cursor_pos.x += 1;
        } else if self.cursor_pos.x == (self.text[self.cursor_pos.y].len() as i32 - 1) as usize
            && self.cursor_pos.y < (self.text.len() as i32 - 1) as usize
        {
            self.cursor_pos.y += 1;
            self.cursor_pos.x = 0;
        }
    }

    /// Writes/overwrites a text file with input data.
    fn write_file(&self) -> Result<()> {
        if self.text.is_empty() {
            return Err(eyre!("The given file is empty."));
        }

        let file_path = self.path.clone() + self.name.as_str();
        let mut file = File::create(&file_path)?;
        _ = file.lock();

        for line in &self.text {
            file.write_all(line.as_bytes())?;
        }

        _ = file.unlock();

        Ok(())
    }

    fn read_file(&mut self, file_path: &str) -> Result<()> {
        let result: Result<()>;
        let mut index: usize = 0;

        let path_data: [String; 2] = seperate_path(file_path);

        let mut tmp_file = TextFile::new(
            path_data[1].clone(),
            path_data[0].clone(),
            CURSOR_COLOUR_NOR,
        );

        match read_lines(file_path) {
            Ok(lines) => {
                result = Ok(());
                for ip in lines.map_while(Result::ok) {
                    if tmp_file.text.len() > index {
                        tmp_file.text[index] = ip;
                    } else {
                        tmp_file.text.push(ip);
                    }

                    if !tmp_file.text[index].ends_with('\n') {
                        tmp_file.text[index].push('\n');
                    }
                    index += 1;
                }

                *self = tmp_file;
            }
            Err(e) => result = Err(e),
        }

        result
    }
}

#[derive(Clone)]
pub struct TextLine {
    text: String,
    cursor_pos: Vec2,
    screen_scroll: Vec2,
}

impl TextLine {
    fn new() -> TextLine {
        TextLine {
            text: String::from(""),
            cursor_pos: Vec2 { x: 0, y: 0 },
            screen_scroll: Vec2 { x: 0, y: 0 },
        }
    }
    fn fill(&mut self, content: String) {
        let length = content.len();
        self.text = content;
        self.cursor_pos.x = length;
    }
    fn reset(&mut self) {
        self.text = "".to_string();
        self.cursor_pos = Vec2 { x: 0, y: 0 };
    }
}

pub struct IndxTextLines {
    lines: Vec<TextLine>,
    index: usize,
}

impl IndxTextLines {
    fn new() -> IndxTextLines {
        IndxTextLines {
            lines: vec![TextLine::new()],
            index: 0,
        }
    }
}

struct App {
    file: TextFile,
    mode: Mode,
    command: TextLine,
    command_result: String,
    prev_commands: IndxTextLines,
    clipboard: Clipboard,
    swapped_to_editing: bool,
}

impl App {
    fn new() -> color_eyre::Result<Self> {
        let mut app = App {
            file: TextFile::new(
                "Test.txt".to_string(),
                "C:\\Users\\blank\\Downloads\\".to_string(),
                CURSOR_COLOUR_NOR,
            ),
            mode: Mode::Normal,
            command: TextLine::new(),
            command_result: "".to_string(),
            prev_commands: IndxTextLines::new(),
            clipboard: Clipboard::new().unwrap(),
            swapped_to_editing: false,
        };

        app.file.text[0].push('\n');

        Ok(app)
    }

    fn handle_event(&mut self, event: Event) -> color_eyre::Result<bool> {
        if let Some(key_event) = event.as_key_event() {
            if key_event.is_press() {
                if self.on_key_press(key_event) {
                    return Ok(true);
                };
            }
            if key_event.is_release() {
                self.on_key_release(key_event);
            }
        }

        Ok(false)
    }

    fn on_key_release(&mut self, key: KeyEvent) {
        match self.mode {
            Mode::Insert => {
                if key.kind == KeyEventKind::Release && key.code == KeyCode::Char('i') {
                    self.swapped_to_editing = false;
                    self.mode = Mode::Insert;
                }
            }
            _ => {}
        }
    }

    fn on_key_press(&mut self, key: KeyEvent) -> bool {
        match self.mode {
            Mode::Command => self.on_command_key(key),
            Mode::Normal => {
                if self.on_normal_key(key) {
                    return true;
                }
            }
            Mode::Insert => self.on_insert_key(key),
        }
        if self.mode != Mode::Command {
            self.on_navigation_key(key);
        }
        false
    }

    fn on_command_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char(c) => {
                if !self.swapped_to_editing {
                    if !self.command.text.is_empty() {
                        self.command.cursor_pos.x += 1;

                        if self.command.cursor_pos.x == self.command.text.len() + 1 {
                            self.command.text.push(c);
                        } else {
                            self.command.text.insert(self.command.cursor_pos.x - 1, c);
                        }
                    } else {
                        self.command.text.push(c);
                        self.command.cursor_pos.x += 1;
                    }
                }
            }
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.command.reset();
                self.prev_commands.index = 0;
            }
            KeyCode::Up => {
                if self.prev_commands.index + 1 < self.prev_commands.lines.len() {
                    self.prev_commands.index += 1;
                }
                self.command = self.prev_commands.lines[self.prev_commands.index].clone();
            }
            KeyCode::Down => {
                if self.prev_commands.index as i32 > 0 {
                    self.prev_commands.index -= 1;
                }
                self.command = self.prev_commands.lines[self.prev_commands.index].clone();
            }
            KeyCode::Enter => self.execute_command(),
            KeyCode::Backspace
                if self.command.cursor_pos.x <= self.command.text.len()
                    && self.command.cursor_pos.x != 0 =>
            {
                self.command.text.remove(self.command.cursor_pos.x - 1);
                if self.command.cursor_pos.x > 0 {
                    self.command.cursor_pos.x -= 1;
                }
            }
            _ => {}
        }
    }

    fn on_normal_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return true,
            KeyCode::Char('i') => {
                self.mode = Mode::Insert;
                self.swapped_to_editing = true;
            }
            KeyCode::Char('h') => self.file.cursor_left(),
            KeyCode::Char('l') => self.file.cursor_right(),
            KeyCode::Char('k') => self.file.cursor_up(),
            KeyCode::Char('j') => self.file.cursor_down(),
            KeyCode::Char(' ') => {
                self.mode = Mode::Command;
                self.command_result = "".to_string();
            }
            KeyCode::Char('w') => match self.file.write_file() {
                Ok(_) => {
                    self.command_result = "Content written successfully.".to_string();
                }
                Err(e) => {
                    self.command_result = format!("Error writing to file: {}", e);
                }
            },
            _ => {}
        }
        false
    }

    fn on_insert_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Char(c) => {
                // Prevents characters from being typed while control is pressed
                if key.modifiers != KeyModifiers::CONTROL && !self.swapped_to_editing {
                    if !self.file.text[self.file.cursor_pos.y].is_empty() {
                        self.file.cursor_pos.x += 1;

                        if self.file.cursor_pos.x
                            == self.file.text[self.file.cursor_pos.y].len() + 1
                        {
                            // open_file.text[open_file.cursor_pos.y].push(c);
                            let len = self.file.text[self.file.cursor_pos.y].len();
                            self.file.text[self.file.cursor_pos.y].insert(len - 1, c);
                        } else {
                            self.file.text[self.file.cursor_pos.y]
                                .insert(self.file.cursor_pos.x - 1, c);
                        }
                    } else {
                        self.file.text[self.file.cursor_pos.y].push(c);
                        self.file.cursor_pos.x += 1;
                    }
                }
            }
            KeyCode::Tab => {
                if !self.swapped_to_editing {
                    let spaces_to_next_tab =
                        f32::ceil((self.file.cursor_pos.x as f32 + 0.1) / 4.0) as usize * 4
                            - self.file.cursor_pos.x;
                    if !self.file.text[self.file.cursor_pos.y].is_empty() {
                        self.file.cursor_pos.x += spaces_to_next_tab;

                        if self.file.cursor_pos.x
                            == self.file.text[self.file.cursor_pos.y].len() + spaces_to_next_tab
                        {
                            self.file.text[self.file.cursor_pos.y]
                                .push_str(" ".repeat(spaces_to_next_tab).as_str());
                        } else {
                            self.file.text[self.file.cursor_pos.y].insert_str(
                                self.file.cursor_pos.x - 1,
                                " ".repeat(spaces_to_next_tab).as_str(),
                            );
                        }
                    } else {
                        self.file.text[self.file.cursor_pos.y]
                            .push_str(" ".repeat(spaces_to_next_tab).as_str());
                        self.file.cursor_pos.x += spaces_to_next_tab;
                    }
                }
            }
            KeyCode::Backspace => {
                if self.file.selected.is_some() {
                    let mut passed = false;
                    if let Some(data) = &mut self.file.selected {
                        clean_slection(&self.file.text, data);

                        match self.file.delete_selection() {
                            Ok(_) => passed = true,
                            Err(e) => self.command_result = format!("Error deleting text: {}", e),
                        }
                    }

                    if passed {
                        self.file.selected = None;
                    }
                } else if self.file.cursor_pos.x <= self.file.text[self.file.cursor_pos.y].len()
                    && self.file.cursor_pos.x != 0
                {
                    self.file.text[self.file.cursor_pos.y].remove(self.file.cursor_pos.x - 1);
                    if self.file.cursor_pos.x > 0 {
                        self.file.cursor_pos.x -= 1;
                    }
                } else if self.file.cursor_pos.x == 0 && self.file.cursor_pos.y != 0 {
                    let next_ln: String = self.file.text[self.file.cursor_pos.y].clone();

                    self.file.cursor_pos.x = self.file.text[self.file.cursor_pos.y - 1].len() - 1;
                    if !self.file.text[self.file.cursor_pos.y].is_empty() {
                        _ = self.file.text[self.file.cursor_pos.y - 1].pop();
                    }

                    self.file.text[self.file.cursor_pos.y - 1].push_str(next_ln.as_str());

                    self.file.text.remove(self.file.cursor_pos.y);

                    self.file.cursor_pos.y -= 1;
                }
            }
            KeyCode::Delete => {
                if self.file.selected.is_some() {
                    let mut passed = false;
                    if let Some(data) = &mut self.file.selected {
                        clean_slection(&self.file.text, data);

                        match self.file.delete_selection() {
                            Ok(_) => passed = true,
                            Err(e) => self.command_result = format!("Error deleting text: {}", e),
                        }
                    }

                    if passed {
                        self.file.selected = None;
                    }
                } else if self.file.cursor_pos.x < self.file.text[self.file.cursor_pos.y].len() - 1
                {
                    self.file.text[self.file.cursor_pos.y].remove(self.file.cursor_pos.x);
                } else if self.file.cursor_pos.x == self.file.text[self.file.cursor_pos.y].len() - 1
                    && self.file.cursor_pos.y != self.file.text.len() - 1
                {
                    let next_ln: String = self.file.text[self.file.cursor_pos.y + 1].clone();
                    _ = self.file.text[self.file.cursor_pos.y].pop();
                    self.file.text[self.file.cursor_pos.y].push_str(next_ln.as_str());

                    self.file.text.remove(self.file.cursor_pos.y + 1);
                }
            }
            KeyCode::Enter if self.file.cursor_pos.y < u16::MAX as usize => {
                if self.file.cursor_pos.x < self.file.text[self.file.cursor_pos.y].len() {
                    let line = self.file.text[self.file.cursor_pos.y].clone();
                    let (before, after) = line.split_at(self.file.cursor_pos.x);

                    let last = after.to_string();
                    let mut first = before.to_string();
                    first.push('\n');

                    self.file.text[self.file.cursor_pos.y] = first;
                    self.file.text.insert(self.file.cursor_pos.y + 1, last);
                } else {
                    if self.file.cursor_pos.y < self.file.text.len() {
                        let mut new_line = "".to_string();
                        new_line.push('\n');
                        self.file.text.insert(self.file.cursor_pos.y + 1, new_line);
                    } else {
                        let mut new_line = "".to_string();
                        new_line.push('\n');
                        self.file.text.push(new_line);
                    }
                }

                self.file.cursor_pos.y += 1;
                self.file.cursor_pos.x = 0;
            }

            _ => {}
        }
    }

    fn on_navigation_key(&mut self, key: KeyEvent) {
        match key.code {
            // Cursor movement for the open file
            KeyCode::Left => {
                self.file.cursor_left();

                if key.modifiers == KeyModifiers::SHIFT {
                    match &mut self.file.selected {
                        Some(selected) => {
                            selected.push(self.file.cursor_pos);
                        }
                        None => self.file.selected = Some(vec![self.file.cursor_pos]),
                    }
                } else {
                    self.file.selected = None;
                }
            }
            KeyCode::Right => {
                self.file.cursor_right();

                if key.modifiers == KeyModifiers::SHIFT {
                    match &mut self.file.selected {
                        Some(selected) => {
                            selected.push(self.file.cursor_pos);
                        }
                        None => self.file.selected = Some(vec![self.file.cursor_pos]),
                    }
                } else {
                    self.file.selected = None;
                }
            }
            KeyCode::Up => {
                let past_pos = self.file.cursor_pos;

                self.file.cursor_up();

                if key.modifiers == KeyModifiers::SHIFT {
                    for iline in self.file.cursor_pos.y..past_pos.y + 1 {
                        if iline == self.file.cursor_pos.y {
                            for ichar in 0..self.file.text[iline].len() {
                                if ichar >= self.file.cursor_pos.x {
                                    match &mut self.file.selected {
                                        Some(selected) => {
                                            selected.push(Vec2 { x: ichar, y: iline });
                                        }
                                        None => {
                                            self.file.selected =
                                                Some(vec![Vec2 { x: ichar, y: iline }])
                                        }
                                    }
                                }
                            }
                        } else if iline == past_pos.y {
                            for ichar in 0..self.file.text[iline].len() {
                                if ichar <= past_pos.x {
                                    match &mut self.file.selected {
                                        Some(selected) => {
                                            selected.push(Vec2 { x: ichar, y: iline });
                                        }
                                        None => {
                                            self.file.selected =
                                                Some(vec![Vec2 { x: ichar, y: iline }])
                                        }
                                    }
                                }
                            }
                        } else {
                            for ichar in 0..self.file.text[iline].len() {
                                match &mut self.file.selected {
                                    Some(selected) => {
                                        selected.push(Vec2 { x: ichar, y: iline });
                                    }
                                    None => {
                                        self.file.selected = Some(vec![Vec2 { x: ichar, y: iline }])
                                    }
                                }
                            }
                        }
                    }

                    match &mut self.file.selected {
                        Some(selected) => {
                            selected.push(self.file.cursor_pos);
                        }
                        None => self.file.selected = Some(vec![self.file.cursor_pos]),
                    }
                } else {
                    self.file.selected = None;
                }
            }
            KeyCode::Down => {
                let past_pos = self.file.cursor_pos;

                self.file.cursor_down();

                if key.modifiers == KeyModifiers::SHIFT {
                    for iline in past_pos.y..self.file.cursor_pos.y + 1 {
                        if iline == self.file.cursor_pos.y {
                            for ichar in 0..self.file.text[iline].len() {
                                if ichar <= self.file.cursor_pos.x {
                                    match &mut self.file.selected {
                                        Some(selected) => {
                                            selected.push(Vec2 { x: ichar, y: iline });
                                        }
                                        None => {
                                            self.file.selected =
                                                Some(vec![Vec2 { x: ichar, y: iline }])
                                        }
                                    }
                                }
                            }
                        } else if iline == past_pos.y {
                            for ichar in 0..self.file.text[iline].len() {
                                if ichar >= past_pos.x {
                                    match &mut self.file.selected {
                                        Some(selected) => {
                                            selected.push(Vec2 { x: ichar, y: iline });
                                        }
                                        None => {
                                            self.file.selected =
                                                Some(vec![Vec2 { x: ichar, y: iline }])
                                        }
                                    }
                                }
                            }
                        } else {
                            for ichar in 0..self.file.text[iline].len() {
                                match &mut self.file.selected {
                                    Some(selected) => {
                                        selected.push(Vec2 { x: ichar, y: iline });
                                    }
                                    None => {
                                        self.file.selected = Some(vec![Vec2 { x: ichar, y: iline }])
                                    }
                                }
                            }
                        }
                    }

                    match &mut self.file.selected {
                        Some(selected) => {
                            selected.push(self.file.cursor_pos);
                        }
                        None => self.file.selected = Some(vec![self.file.cursor_pos]),
                    }
                } else {
                    self.file.selected = None;
                }
            }

            KeyCode::Char('c') => {
                if key.modifiers == KeyModifiers::CONTROL
                    && let Some(selected) = &mut self.file.selected
                {
                    let mut selected_text: String = "".to_string();
                    clean_slection(&self.file.text, selected);

                    selected.sort_by_key(|p| (p.y, p.x));
                    reverse(selected);

                    for pos in selected {
                        selected_text.insert(
                            0,
                            self.file.text[pos.y].chars().collect::<Vec<char>>()[pos.x],
                        )
                    }

                    if let Err(e) = self.clipboard.set_text(selected_text) {
                        self.command_result = format!("Error copying text: {}", e);
                    }
                }
            }
            KeyCode::Char('v') if key.modifiers == KeyModifiers::CONTROL => {
                match self.clipboard.get_text() {
                    Ok(text) => match self.file.insert_at_cursor(text.as_str()) {
                        Err(e) => self.command_result = format!("Error inserting text: {}", e),
                        Ok(_) => {
                            self.file.selected = None;
                        }
                    },
                    Err(e) => self.command_result = format!("Error fetching clipboard text: {}", e),
                }
            }
            _ => {}
        }
    }

    fn execute_command(&mut self) {
        let mut is_basic = true;

        self.prev_commands.index = 0;

        // Saving command to list of previous commands
        let mut tmp_line = TextLine::new();
        tmp_line.fill(self.command.text.clone());
        self.prev_commands.lines.insert(1, tmp_line);

        // Basic commands
        match self.command.text.as_str() {
            "gavia immer" => match self.file.insert_at_cursor("what a common loon...") {
                Ok(_) => {}
                Err(value) => self.command_result = value.to_string(),
            },
            "write" | "w" => match self.file.write_file() {
                Ok(_) => {
                    self.command_result = "Content written successfully.".to_string();
                }
                Err(e) => {
                    self.command_result = format!("Error writing to file: {}", e);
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

            for index in 0..self.command.text.len() {
                if self.command.text.chars().collect::<Vec<char>>()[index] == ':' {
                    is_arg = true;
                }
                if is_arg {
                    argument.push(self.command.text.chars().collect::<Vec<char>>()[index]);
                } else {
                    command.push(self.command.text.chars().collect::<Vec<char>>()[index]);
                }
            }

            if argument.is_empty() {
                self.command_result = "No argument provided.".to_string();
            } else {
                argument.remove(0);

                match command.as_str() {
                    "rename" => {
                        self.file.name = argument.clone();
                        self.command_result = format!("Renamed file to: {}", argument);
                    }
                    "relocate" | "rpos" => {
                        self.file.path = argument.clone();
                        self.command_result = format!("Relocated file to: {}", argument);
                    }
                    "read" | "open" | "r" => match self.file.read_file(&argument) {
                        Ok(_) => {
                            self.command_result = "Content read successfully.".to_string();
                        }
                        Err(e) => {
                            self.command_result = format!("Error reading file: {}", e);
                        }
                    },
                    _ => {}
                }
            }
        }

        self.command.reset();
        self.mode = Mode::Normal;
    }
}

static CURSOR_COLOUR_NOR: [u8; 3] = [66, 139, 255];
static CURSOR_COLOUR_INS: [u8; 3] = [251, 84, 43];

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let mut app = App::new()?;

    ratatui::run(|terminal| {
        loop {
            terminal.draw(|frame| render(frame, &mut app))?;
            if app.handle_event(event::read()?)? {
                break Ok(()); // quitting
            }
            match app.mode {
                Mode::Insert => app.file.cursor_colour = CURSOR_COLOUR_INS,
                _ => app.file.cursor_colour = CURSOR_COLOUR_NOR,
            }
        }
    })
}

/// Render the UI.
fn render(
    frame: &mut Frame,
    App {
        file: text_file,
        mode: typing_mode,
        command: command_text,
        command_result,
        prev_commands: _,
        clipboard: _,
        swapped_to_editing: _,
    }: &mut App,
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

    let mode_text: String = if *typing_mode == Mode::Insert {
        String::from("--INSERT--")
    } else if *typing_mode == Mode::Command {
        String::from("--INVOKE--")
    } else {
        String::from("--NORMAL--")
    };

    let bottom_left = Line::from(Span::from(mode_text).bold());
    frame.render_widget(bottom_left.left_aligned(), bottom);

    let mut cmd_text = command_text.clone();
    if command_text.text.is_empty() && !command_result.is_empty() {
        cmd_text.text = command_result.to_owned();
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
    text: &[String],
    title: String,
    show_cursor: bool,
    cursor_pos: &Vec2,
) {
    let mut lines: Vec<Line> = vec![Line::from("")];
    for (index, line) in text.iter().enumerate() {
        if index == cursor_pos.y {
            let cursor_line: Line;

            if show_cursor {
                if cursor_pos.x > line.len() {
                    cursor_line = Line::from_iter([Span::from(line.clone()), Span::from(" ")]);
                } else if cursor_pos.x == line.len() {
                    cursor_line = Line::from_iter([
                        Span::from(line.clone()),
                        Span::from(" ").style(Modifier::REVERSED),
                    ]);
                } else {
                    let mut begin_text = line.clone();
                    let mut end_text = begin_text.split_off(cursor_pos.x);
                    let mut cursor_text = String::from("");
                    if !end_text.is_empty() {
                        cursor_text = end_text.remove(0).to_string();
                    }

                    cursor_line = Line::from_iter([
                        Span::from(begin_text),
                        Span::from(cursor_text).style(Modifier::REVERSED),
                        Span::from(end_text),
                    ]);
                }
            } else {
                cursor_line = Line::from(Span::from(line.clone()));
            }

            if index == 0 {
                lines[0] = cursor_line;
            } else {
                lines.push(cursor_line);
            }
        } else {
            if index == 0 {
                lines[0] = Line::from(Span::from(line.clone()));
            } else {
                lines.push(Line::from(Span::from(line.clone())));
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

    for (index, line) in text.iter().enumerate() {
        let current_line: Line;

        if index >= (cursor_pos.y as i32 - area.height as i32) as usize
            || index <= (cursor_pos.y as i32 + area.height as i32) as usize
        {
            match &selected {
                Some(data) => {
                    let mut new_line: String = "".to_string();
                    for c in line.chars() {
                        if c == '\n' {
                            new_line.push(' ')
                        } else {
                            new_line.push(c)
                        }
                    }

                    if new_line.is_empty() {
                        new_line.push(' ');
                    }

                    current_line =
                        highlight_text(&new_line, index, data, cursor_pos, *cursor_colour);
                }
                None => {
                    if show_cursor {
                        let mut new_line: String = "".to_string();
                        for c in line.chars() {
                            if c == '\n' {
                                new_line.push(' ')
                            } else {
                                new_line.push(c)
                            }
                        }

                        if new_line.is_empty() {
                            new_line.push(' ');
                        }
                        current_line = highlight_text(
                            &new_line,
                            index,
                            &vec![*cursor_pos],
                            cursor_pos,
                            *cursor_colour,
                        );
                    } else {
                        let mut new_line: String = "".to_string();
                        for c in line.chars() {
                            if c == '\n' {
                                new_line.push(' ')
                            } else {
                                new_line.push(c)
                            }
                        }

                        if new_line.is_empty() {
                            new_line.push(' ');
                        }

                        current_line = Line::from(new_line);
                    }
                }
            }
        } else {
            current_line = Line::from("");
        }

        if index == 0 {
            lines[0] = current_line.style(Color::White);
        } else {
            lines.push(current_line.style(Color::White));
        }

        let line_number_text: String = if index
            >= (cursor_pos.y as i32 - area.height as i32) as usize
            || index <= (cursor_pos.y as i32 + area.height as i32) as usize
        {
            format!("{} ", index)
        } else {
            "".to_string()
        };

        if index == 0 {
            if cursor_pos.y == index {
                number_lines[0] = Line::from(line_number_text).style(Color::Blue);
            } else {
                number_lines[0] = Line::from(line_number_text).style(Color::LightBlue);
            }
        } else {
            if cursor_pos.y == index {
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
            if !end_text.is_empty() {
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

fn read_lines(file_path: &str) -> Result<Lines<BufReader<File>>> {
    let file = File::open(file_path)?;
    Ok(BufReader::new(file).lines())
}

fn seperate_path(file_path: &str) -> [String; 2] {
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

    [path, name]
}

pub fn highlight_text(
    line: &str,
    line_index: usize,
    selection: &Vec<Vec2>,
    cursor_pos: &Vec2,
    cursor_colour: [u8; 3],
) -> Line<'static> {
    let mut vec_line: Vec<Span> = vec![];
    for char in line.chars() {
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

    Line::from_iter(vec_line)
}

fn insert_text(text: &mut [String], pos: &Vec2, ins_text: &str) -> Result<(), ErrReport> {
    if pos.y <= text.len() {
        text[pos.y].insert_str(pos.x, ins_text);

        Ok(())
    } else {
        return Err(eyre!("position ({}, {}) is out of range", pos.x, pos.y));
    }
}

pub fn remvdupe(data: &mut Vec<Vec2>) {
    let mut tmp: Vec<Vec2> = vec![];

    for value in &mut *data {
        let mut matches = false;
        for value1 in &mut tmp {
            if value == value1 {
                matches = true;
            }
        }
        if !matches {
            tmp.push(*value);
        }
    }

    *data = tmp;
}

pub fn clean_slection(text: &[String], selection: &mut Vec<Vec2>) {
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
        if changed && new_text[iline].is_empty() {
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
                smallest = *pos;
            }
        }

        for (iline, item) in new_text.iter().enumerate() {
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
                text.push(item.clone())
            }
        }
        if text.len() != new_text.len() && smallest.y + 1 < text.len() {
            let next_ln: String = text[smallest.y + 1].clone();
            text[smallest.y].push_str(next_ln.as_str());

            text.remove(smallest.y + 1);
        }

        if text.is_empty() {
            text.push("".to_string());
        }

        Ok("passed".to_string())
    } else {
        Err(eyre!("The selection is out of range."))
    }
}

pub fn reverse(vec: &mut [Vec2]) {
    let vec_len = vec.len();
    for index in 0..((vec_len / 2) as f32).floor() as usize {
        vec.swap(index, vec_len - index - 1);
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
        let mut file = TextFile::new("name".to_string(), "path".to_string(), [0, 0, 0]);
        file.text = vec![
            "Hello\n".to_string(),
            "world\n".to_string(),
            "!\n".to_string(),
        ];
        file.cursor_pos = Vec2 { x: 2, y: 1 };
        file.selected = Some(vec![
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
        ]);
        let passed: bool;

        match file.delete_selection() {
            Ok(_) => passed = true,
            _ => passed = false,
        }

        assert_eq!(passed, true);
        assert_eq!(file.text, vec!["Hell!\n".to_string()]);
        assert_eq!(file.cursor_pos, Vec2 { x: 4, y: 0 });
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
